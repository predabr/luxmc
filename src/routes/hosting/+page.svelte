<script lang="ts">
    import { goto } from "$app/navigation";
    import { ArrowLeft } from "lucide-svelte";
    import { button } from "$lib/components/ui/button";
    import { translateUi as uiText } from "$lib/i18n/useTranslation.svelte";
    import RoomPanel from "$lib/components/friends/RoomPanel.svelte";
</script>
<svelte:head><title>{uiText("dedicatedHosting.playTogether")} · Luxmc</title></svelte:head>
<div class="mx-auto w-full max-w-5xl animate-fade-in space-y-5 pb-8">
    <button type="button" class={button({ variant: "ghost", size: "md" })} onclick={() => goto("/friends")}><ArrowLeft class="h-5 w-5" />{uiText("nav.friends")}</button>
    <RoomPanel />
</div>
