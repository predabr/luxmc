<script lang="ts">
import { translateUi as uiText, currentUiLocale } from "$lib/i18n/useTranslation.svelte";
    import { button as launcherButton } from "$lib/components/ui/button";
    import { onMount } from "svelte";
    import { newsState } from "$lib/stores/news.svelte";
    onMount(() => { void newsState.load(); });
	import Heading from "$lib/components/ui/Heading.svelte";
	import Card from "$lib/components/ui/Card.svelte";
	import ChangelogPanel from "$lib/components/ui/ChangelogPanel.svelte";
	import { 
		Newspaper, 
		Sparkles, 
		ExternalLink, 
		Radio, 
		Tag, 
		Calendar, 
		Flame, 
		ShieldCheck, 
		Cpu, 
		Globe, 
		CheckCircle2,
		Sliders
	} from "lucide-svelte";
	
	import { openUrl } from "@tauri-apps/plugin-opener";

	type LauncherArticle = {
		id: string;
		title: string;
		tag: string;
		tagColor: string;
		date: string;
		summary: string;
		highlights: string[];
		version?: string;
		link?: string;
		image: string;
	};

	const launcherNews: LauncherArticle[] = $derived([
        {
            id: "polish-2026-10-06",
            title: uiText("latestPolish.title"),
            tag: "3.1.0",
            tagColor: "text-brand-400 bg-brand-500/10 border-brand-500/30",
            date: "2026-10-06",
            version: "v3.1.0",
            image: "/news_1.jpg",
            summary: uiText("latestPolish.summary"),
            highlights: ["creation", "catalog", "appearance"].map(key => uiText(`latestPolish.${key}`))
        },
        {
            id: "v3.0.0",
            title: uiText("release3.title"),
            tag: "3.0",
            tagColor: "text-brand-400 bg-brand-500/10 border-brand-500/30",
            date: "2026-10-05",
            version: "v3.0.0",
            image: "/news_1.jpg",
            summary: uiText("release3.summary"),
            highlights: ["appearance", "skins", "content", "social", "updates"].map(key => uiText(`release3.${key}`)),
            link: "https://github.com/predabr/luxmc/releases/tag/v3.0.0"
        },
		{
			id: "v2.0.2",
			title: uiText("ui.d05d6076df593be8"),
			tag: "Hotfix",
			tagColor: "text-success bg-success/10 border-success/30",
			date: "28 de Setembro, 2026",
			version: "v2.0.2",
			image: "/news_1.jpg",
			summary: uiText("ui.d9dd7981b343ed2b"),
			highlights: [
				uiText("ui.406b155788ea227f"),
				uiText("ui.4f9ae0da40497eaa"),
				uiText("ui.0090fb5de03ddb62"),
				uiText("ui.fabd1dc579c5aa69"),
				uiText("ui.cd9d119904babd9d"),
				uiText("ui.a0ff55212743dab4")
			],
			link: "https://luxmc-official-3.sldz.shop"
		},
		{
			id: "v2.0.1",
			title: uiText("ui.2e815bd562b6418c"),
			tag: "Oficial",
			tagColor: "text-warning bg-warning/10 border-warning/30",
			date: "28 de Setembro, 2026",
			version: "v2.0.1",
			image: "/news_1.jpg",
			summary: uiText("ui.89e8aafdb7738026"),
			highlights: [
				uiText("ui.952e6935c7823d18"),
				"Suporte a Feral GameMode, MangoHud, GPU Dedicada e Gamescope no Linux e Windows",
				uiText("ui.0fda044922482302"),
				uiText("ui.bf90e88095e4ecd8"),
				uiText("ui.8a402f9eaeba58d2")
			],
			link: "https://luxmc-official-3.sldz.shop"
		},
		{
			id: "v2.0.0",
			title: uiText("ui.862b234fda958684"),
			tag: "Oficial",
			tagColor: "text-warning bg-warning/10 border-warning/30",
			date: "27 de Setembro, 2026",
			version: "v2.0.0",
			image: "/news_1.jpg",
			summary: uiText("ui.1ac3832574384277"),
			highlights: [
				uiText("ui.a55ba9203f33a180"),
				uiText("ui.d052a2ae110003ce"),
				uiText("ui.a16708645bc7060c"),
				uiText("ui.bb4ee284878ded9b"),
				uiText("ui.19be1747280647d3")
			],
			link: "https://luxmc-official-3.sldz.shop/#destaques"
		},
		{
			id: "v1.9.2",
			title: uiText("ui.b0ec68f51f5ceac6"),
			tag: "Oficial",
			tagColor: "text-warning bg-warning/10 border-warning/30",
			date: "20 de Setembro, 2026",
			version: "v1.9.2",
			image: "/news_1.jpg",
			summary: uiText("ui.b945108fc4ed55d8"),
			highlights: [
				uiText("ui.ab8debedbcd9234f"),
				uiText("ui.ffec3b78fca7316d"),
				uiText("ui.170ee654508e01af"),
				uiText("ui.8bbb8dcfb9e00775"),
				uiText("ui.2fd10527b9912607")
			],
			link: "https://luxmc-official-3.sldz.shop/#destaques"
		},
		{
			id: "v1.7.7",
			title: uiText("ui.285a4a6dc4b26f5d"),
			tag: "Oficial",
			tagColor: "text-success bg-success/10 border-success/30",
			date: "20 de Setembro, 2026",
			version: "v1.7.7",
			image: "/news_1.jpg",
			summary: uiText("ui.0425ec60f7de9623"),
			highlights: [
				uiText("ui.3c48838a82c3dde4"),
				uiText("ui.868680ab3adfd364"),
				uiText("ui.bdeb127f2c6e6e38"),
				uiText("ui.c8c8b2f76ad805aa"),
				uiText("ui.252cbc324c42d602")
			],
			link: "https://luxmc-official-3.sldz.shop/#destaques"
		},
		{
			id: "v1.7.6",
			title: uiText("ui.1c6695f79ab5078a"),
			tag: "Oficial",
			tagColor: "text-success bg-success/10 border-success/30",

			date: "20 de Setembro, 2026",
			version: "v1.7.6",
			image: "/news_1.jpg",
			summary: uiText("ui.096d2e6121729927"),
			highlights: [
				uiText("ui.369498434fdd39f4"),
				uiText("ui.0b98e28831100ee5"),
				uiText("ui.08f3db03d3231c8a"),
				uiText("ui.dc34523bec6cd82f"),
				"Consumo reduzido para menos de 85 MB de RAM em repouso"
			],
			link: "https://luxmc-official-3.sldz.shop/#destaques"
		},
		{
			id: "v1.7.5",
			title: uiText("ui.78a4a3c2094f520e"),
			tag: "Oficial",
			tagColor: "text-success bg-success/10 border-success/30",
			date: "19 de Setembro, 2026",
			version: "v1.7.5",
			image: "/news_1.jpg",
			summary: uiText("ui.cbc2ab335e51d833"),
			highlights: [
				uiText("ui.76f2b171999ace50"),
				uiText("ui.94d9592a021f722a"),
				uiText("ui.f7c8688222a21ebe"),
				uiText("ui.a9bed1602167fdcd"),
				uiText("ui.db03c8d72fc71e64"),
				uiText("ui.19da4f5cb0f4f908")
			],
			link: "https://luxmc-official-3.sldz.shop/#releases"
		},
		{
			id: "v1.7.4",
			title: uiText("ui.6aefc3733d8ff056"),
			tag: "Oficial",
			tagColor: "text-success bg-success/10 border-success/30",
			date: "18 de Setembro, 2026",
			version: "v1.7.4",
			image: "/news_1.jpg",
			summary: uiText("ui.2a1f490346077e93"),
			highlights: [
				uiText("ui.10d19756db00943d"),
				"Download concorrente com pool de 6 workers e espelhos de CDN resilientes (Edge, Mediafilez)",
				uiText("ui.c22f058a9b4e0a10"),
				uiText("ui.6ffca4c4426897c7"),
				uiText("ui.fdb88223360e88a2")
			],
			link: "https://luxmc-official-3.sldz.shop/#releases"
		},
		{
			id: "v1.7.3",
			title: uiText("ui.fa5205d0d40662c9"),
			tag: "Oficial",
			tagColor: "text-info bg-info/10 border-info/30",
			date: "18 de Setembro, 2026",
			version: "v1.7.3",
			image: "/news_1.jpg",
			summary: uiText("ui.85a9ff3016b236b4"),
			highlights: [
				uiText("ui.0ebe37a05e777add"),
				uiText("ui.1bc603cc01017a00"),
				uiText("ui.8fd495197fa8e1cc"),
				uiText("ui.1ddb12a965b032dc"),
				uiText("ui.0a47ae1305f6e136")
			],
			link: "https://luxmc-official-3.sldz.shop/#releases"
		},
		{
			id: "v1.7.2",
			title: uiText("ui.23de5f9b1fac72b8"),
			tag: "Ecossistema",
			tagColor: "text-info bg-info/10 border-info/30",
			date: "17 de Setembro, 2026",
			version: "v1.7.2",
			image: "/news_2.jpg",
			summary: uiText("ui.a333a28110216834"),
			highlights: [
				uiText("ui.915ae50070789650"),
				uiText("ui.422e2777c699f4ce"),
				uiText("ui.2febcf68a5a44202"),
				uiText("ui.a7a647bcdd203080")
			],
			link: "https://luxmc-official-3.sldz.shop"
		},
		{
			id: "v1.7.0",
			title: uiText("ui.2634d53dad9751d9"),
			tag: "Recurso",
			tagColor: "text-amethyst-300 bg-amethyst-500/10 border-amethyst-400/30",
			date: "14 de Setembro, 2026",
			version: "v1.7.0",
			image: "/news_3.jpg",
			summary: uiText("ui.aaff198025de76ab"),
			highlights: [
				uiText("ui.9c490ae8163316d8"),
				uiText("ui.942166f7fc3901ee"),
				uiText("ui.5158d73a8ba1db05")
			],
			link: "https://luxmc-official-3.sldz.shop"
		},
		{
			id: "v1.6.5",
			title: uiText("ui.f4c1660f63f6fb62"),
			tag: uiText("ui.50289b98d5904394"),
			tagColor: "text-warning bg-warning/10 border-warning/30",
			date: "10 de Setembro, 2026",
			version: "v1.6.5",
			image: "/news_4.jpg",
			summary: uiText("ui.d53f3e061bd5f0e6"),
			highlights: [
				uiText("ui.35134f7e37f446dc"),
				uiText("ui.f549caaa9f79b580"),
				uiText("ui.bb37364bf8f81835")
			],
			link: "https://luxmc-official-3.sldz.shop"
		}
	]);

	const officialNews: LauncherArticle[] = $derived(
		newsState.items.map((item) => ({
			...item,
			tag: item.category,
			tagColor: "text-success bg-success/10 border-success/30",
			highlights: [],
			date: new Date(`${item.date}T12:00:00Z`).toLocaleDateString(currentUiLocale(), { timeZone: "UTC" })
		}))
	);

	async function openWebsite(url?: string) {
		const target = url || "https://luxmc-official-3.sldz.shop";
		try {
			await openUrl(target);
		} catch {
			window.open(target, "_blank");
		}
	}
</script>

<div class="lux-page-enter mx-auto flex h-full w-full max-w-5xl flex-col gap-6 overflow-y-auto pb-12 text-left custom-scrollbar">
	<header data-solid-surface class="product-header flex flex-col justify-between gap-4 rounded-2xl border border-border bg-surface-card p-5 shadow-soft md:flex-row md:items-center">
		<div class="flex items-center gap-3">
			<div class="grid h-12 w-12 shrink-0 place-items-center rounded-xl border border-brand-500/30 bg-brand-500/15 text-brand-400">
				<Newspaper class="h-6 w-6" />
			</div>
			<div>
				<h1 class="flex flex-wrap items-center gap-2.5 text-2xl font-semibold tracking-tight text-fg">
					{uiText("ui.a698fb88fcb732dd")}
					<span class="text-xs font-bold px-2 py-0.5 rounded-full bg-success/15 text-success border border-success/30">
						{uiText("ui.301b911d50083056")}
					</span>
				</h1>
				<p class="mt-1 text-sm text-fg-muted">{uiText("ui.3ad808a60d02d8dc")}</p>
			</div>
		</div>

		<div class="flex items-center gap-3">
			<button
				type="button"
				onclick={() => openWebsite("https://luxmc-official-3.sldz.shop")}
				class={launcherButton({ variant: "secondary", size: "md" })}
			>
				<Globe class="h-5 w-5 shrink-0 text-brand-400" />
				<span>{uiText("ui.969d6043dbac376f")}</span>
				<ExternalLink class="h-4 w-4 shrink-0 text-fg-subtle" />
			</button>
		</div>
	</header>

	<div class="flex flex-wrap items-center justify-between gap-3 text-xs text-fg-muted" role="status">
		<span>{newsState.loading ? uiText("ui.d449a2691da0e880") : newsState.error || (newsState.offline ? uiText("ui.9198ccb48ed7bd1c") : uiText("ui.72ac8ad3be3dd73b", {arg0: (new Date(newsState.updatedAt).toLocaleTimeString(currentUiLocale()))}))}</span>
		<button type="button" class={launcherButton({ variant: "ghost", size: "md" })} disabled={newsState.loading} onclick={() => newsState.load(true)}>{uiText("ui.8f1e47af1f2c6d7f")}</button>
	</div>
	{#if newsState.error && !newsState.loading}
		<p role="alert" data-solid-surface class="rounded-xl border border-danger/40 bg-surface-card p-4 text-left text-sm font-medium text-danger">{newsState.error}</p>
	{/if}
	{#if true}
		{#if !newsState.loading && officialNews.length === 0}
			<div role="status" data-solid-surface class="flex flex-col items-start gap-3 rounded-2xl border border-dashed border-border bg-surface-card p-6 text-left">
				<Newspaper class="h-7 w-7 text-fg-subtle" />
				<p class="text-sm font-medium text-fg-muted">{uiText("news.noItems")}</p>
				<button type="button" class={launcherButton({ variant: "secondary", size: "md" })} onclick={() => newsState.load(true)}>{uiText("news.refresh")}</button>
			</div>
		{/if}
		{#if officialNews.length > 0}
			{@const featured = officialNews[0]}
			<article data-solid-surface class="group relative flex flex-col overflow-hidden rounded-2xl border border-brand-400/25 bg-surface-card shadow-soft lg:flex-row">
				<div class="relative h-60 overflow-hidden bg-surface-raised p-3 lg:h-auto lg:w-1/2">
					<img loading="lazy" decoding="async" 
						src={featured.image} 
						alt={featured.title} 
						class="h-full w-full rounded-xl object-cover"
					/>
				</div>

				<div class="relative flex flex-col justify-between space-y-4 p-6 md:p-7 lg:w-1/2">
					<div class="space-y-3">
						<div class="flex items-center gap-2 flex-wrap">
							<span class="rounded-md border border-brand-400/35 bg-brand-500/15 px-2.5 py-1 text-[11px] font-bold uppercase tracking-wider text-brand-300">{uiText("news.featured")}</span>
							<span class="text-[11px] font-bold px-2.5 py-1 rounded-md border {featured.tagColor}">
								{featured.tag}
							</span>
							{#if featured.version}
								<span class="text-[11px] font-mono font-bold bg-fg/[0.08] border border-fg/10 px-2.5 py-0.5 rounded-md text-fg/90">
									{featured.version}
								</span>
							{/if}
							<span class="text-xs text-fg-muted flex items-center gap-1 ml-auto">
								<Calendar class="w-3.5 h-3.5" />
								{featured.date}
							</span>
						</div>

						<h2 class="text-xl md:text-2xl font-bold tracking-tight text-fg group-hover:text-brand-300 transition-colors">
							{featured.title}
						</h2>

						<p class="text-xs md:text-sm text-fg-muted leading-relaxed">
							{featured.summary}
						</p>

						{#if featured.highlights.length > 0}
						<div class="pt-1">
							<h3 class="text-[11px] font-bold uppercase tracking-wider text-brand-400 mb-2 flex items-center gap-1.5">
								<Sparkles class="w-3.5 h-3.5" /> {uiText("ui.f3bec1b7ad6df31a")}
							</h3>
							<div class="grid grid-cols-1 gap-1.5">
								{#each featured.highlights.slice(0, 3) as hl}
									<div data-solid-surface class="flex items-start gap-2 rounded-lg border border-border bg-surface-raised px-3 py-2.5 text-left text-xs text-fg">
										<CheckCircle2 class="w-3.5 h-3.5 text-brand-400 shrink-0 mt-0.5" />
										<span>{hl}</span>
									</div>
								{/each}
							</div>
						</div>
						{/if}
					</div>

					<div class="flex items-center justify-start border-t border-border pt-3">
						<button
							type="button"
							onclick={() => openWebsite(featured.link)}
							class={launcherButton({ variant: "primary", size: "lg" })}
						>
							<span>{uiText("ui.664e7082f85b56f5")}</span>
							<ExternalLink class="h-5 w-5 shrink-0" />
						</button>
					</div>
				</div>
			</article>
		{/if}

		<div class="space-y-3 pt-1">
			<div class="flex items-center justify-between">
				<h3 class="text-xs font-bold uppercase tracking-wider text-fg-muted">{uiText("ui.f1bca52a404d541e")}</h3>
				<span class="font-mono text-xs text-fg-subtle tabular-nums">{uiText("news.articlesCount", { count: Math.max(0, officialNews.length - 1) })}</span>
			</div>

			<div class="lux-list-stagger grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
				{#each officialNews.slice(1) as article (article.id)}
					<article data-solid-surface class="lux-card-interactive group flex flex-col justify-between overflow-hidden rounded-2xl border border-border bg-surface-card p-3 shadow-soft">
						<div class="relative h-36 w-full overflow-hidden rounded-xl bg-surface-raised">
							<img loading="lazy" decoding="async" 
								src={article.image} 
								alt={article.title} 
								class="h-full w-full rounded-xl object-cover"
							/>
						</div>

						<div class="flex flex-1 flex-col justify-between gap-3.5 px-1 pb-1 pt-4">
							<div class="space-y-1.5">
								<div class="flex items-center justify-between text-[10.5px] text-fg-subtle">
									<span class="rounded-md border px-2 py-0.5 text-[10px] font-bold {article.tagColor}">{article.tag}</span>
									<span class="font-mono font-semibold text-fg-muted">{article.version || uiText("news.articleFallback")}</span>
									<span>{article.date}</span>
								</div>

								<h4 class="text-sm font-bold text-fg group-hover:text-brand-300 transition-colors leading-snug line-clamp-2">
									{article.title}
								</h4>

								<p class="text-xs text-fg-muted leading-relaxed line-clamp-3">
									{article.summary}
								</p>
							</div>

							<div class="flex items-center justify-between gap-3 border-t border-border pt-3">
								<span class="text-[10.5px] text-fg-subtle">{uiText("ui.d3094029aa08ec2c")}</span>
								<button
									type="button"
									onclick={() => openWebsite(article.link)}
									class={launcherButton({ variant: "ghost", size: "md" })}
								>
									<span>{uiText("ui.62c95076dbeb3160")}</span>
									<ExternalLink class="h-4 w-4 shrink-0" />
								</button>
							</div>
						</div>
					</article>
				{/each}
			</div>
		</div>

	{:else}
		<Card>
			{#snippet header()}
				<div class="flex items-center gap-2">
					<Sliders class="h-5 w-5 shrink-0 text-brand-400" />
					<span class="font-medium text-fg">{uiText("ui.dfd2f97727f4e2e8")}</span>
				</div>
			{/snippet}
			<ChangelogPanel />
		</Card>
	{/if}
</div>
