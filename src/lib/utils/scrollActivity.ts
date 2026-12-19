import { appState } from "$lib/stores/app.svelte";

export function scrollActivity(node: HTMLElement) {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let deadline = 0;
    const finish = () => {
        timer = undefined;
        if (performance.now() < deadline) {
            timer = setTimeout(finish, deadline - performance.now());
            return;
        }
        if (appState.isScrolling) {
            appState.isScrolling = false;
        }
        document.documentElement.classList.remove("scroll-active");
    };
    const handleScroll = () => {
        deadline = performance.now() + 180;
        if (!appState.isScrolling) {
            appState.isScrolling = true;
            document.documentElement.classList.add("scroll-active");
        }
        if (!timer) {
            timer = setTimeout(finish, 180);
        }
    };
    node.addEventListener("scroll", handleScroll, { capture: true, passive: true });
    return {
        destroy() {
            node.removeEventListener("scroll", handleScroll, true);
            clearTimeout(timer);
            timer = undefined;
            deadline = 0;
            if (appState.isScrolling) {
                appState.isScrolling = false;
            }
            document.documentElement.classList.remove("scroll-active");
        }
    };
}
