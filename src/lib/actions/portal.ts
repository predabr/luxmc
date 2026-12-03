export function portal(node: HTMLElement, target?: HTMLElement | null) {
	const host = target ?? (typeof document !== "undefined" ? document.body : null);
	if (!host) return {};

	host.appendChild(node);

	return {
		update(nextTarget?: HTMLElement | null) {
			const nextHost = nextTarget ?? document.body;
			if (nextHost && node.parentElement !== nextHost) {
				nextHost.appendChild(node);
			}
		},
		destroy() {
			if (node.parentNode) {
				node.parentNode.removeChild(node);
			}
		}
	};
}
