import { appState } from "$lib/stores/app.svelte";

export function scrollActivity(node: HTMLElement) {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const finish = () => {
        appState.isScrolling = false;
    };
    const handleScroll = () => {
        if (!appState.isScrolling) {
            appState.isScrolling = true;
        }
        clearTimeout(timer);
        timer = setTimeout(finish, 180);
    };
    node.addEventListener("scroll", handleScroll, { capture: true, passive: true });
    return {
        destroy() {
            node.removeEventListener("scroll", handleScroll, true);
            clearTimeout(timer);
            finish();
        }
    };
}
