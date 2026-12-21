export interface PointerDragOptions {
	enabled?: boolean;
	threshold?: number;
	targetSelector: string;
	ignoreSelector?: string;
	onStart?: () => void;
	onOver?: (target: HTMLElement | null) => void;
	onDrop?: (target: HTMLElement | null) => void;
	onCancel?: () => void;
	onEnd?: () => void;
}

const DEFAULT_IGNORE = "button, a, input, select, textarea, [data-no-pointer-drag]";

export function pointerDrag(node: HTMLElement, initialOptions: PointerDragOptions) {
	let options = initialOptions;
	let pointerId: number | null = null;
	let startX = 0;
	let startY = 0;
	let offsetX = 0;
	let offsetY = 0;
	let active = false;
	let cancelled = false;
	let ghost: HTMLElement | null = null;
	let lastTarget: HTMLElement | null = null;
	let lastX = 0;
	let lastY = 0;
	let scrollFrame = 0;
	let scrollParent: HTMLElement | null = null;
	let previousCursor = "";
	let previousUserSelect = "";

	function findScrollParent(): HTMLElement | null {
		let current: HTMLElement | null = node.parentElement;
		while (current) {
			const style = getComputedStyle(current);
			if (/(auto|scroll)/.test(style.overflowY) && current.scrollHeight > current.clientHeight) return current;
			current = current.parentElement;
		}
		return (document.scrollingElement as HTMLElement | null) ?? null;
	}

	function targetAt(x: number, y: number): HTMLElement | null {
		const element = document.elementFromPoint?.(x, y);
		if (!(element instanceof Element)) return null;
		return element.closest<HTMLElement>(options.targetSelector);
	}

	function moveGhost(x: number, y: number) {
		if (!ghost) return;
		ghost.style.transform = `translate(${x - offsetX}px, ${y - offsetY}px) scale(0.98)`;
	}

	function autoScroll() {
		scrollFrame = 0;
		if (!active || !scrollParent) return;
		const rect = scrollParent === document.scrollingElement
			? { top: 0, bottom: window.innerHeight }
			: scrollParent.getBoundingClientRect();
		const edge = 48;
		let delta = 0;
		if (lastY < rect.top + edge) delta = -Math.ceil((rect.top + edge - lastY) / 4);
		else if (lastY > rect.bottom - edge) delta = Math.ceil((lastY - (rect.bottom - edge)) / 4);
		if (delta !== 0) {
			scrollParent.scrollTop += delta;
			updateTarget(lastX, lastY);
		}
		scrollFrame = requestAnimationFrame(autoScroll);
	}

	function updateTarget(x: number, y: number) {
		const target = targetAt(x, y);
		if (target !== lastTarget) {
			lastTarget = target;
			options.onOver?.(target);
		}
	}

	function activate(event: PointerEvent) {
		active = true;
		const rect = node.getBoundingClientRect();
		offsetX = startX - rect.left;
		offsetY = startY - rect.top;
		ghost = node.cloneNode(true) as HTMLElement;
		ghost.setAttribute("data-pointer-drag-ghost", "");
		ghost.removeAttribute("id");
		ghost.querySelectorAll("[id]").forEach((child) => child.removeAttribute("id"));
		Object.assign(ghost.style, {
			position: "fixed",
			left: "0",
			top: "0",
			width: `${rect.width}px`,
			height: `${rect.height}px`,
			margin: "0",
			pointerEvents: "none",
			opacity: "0.88",
			zIndex: "1000",
			boxShadow: "0 18px 44px rgb(0 0 0 / 0.45)",
			transition: "none",
			animation: "none"
		});
		document.body.appendChild(ghost);
		moveGhost(event.clientX, event.clientY);
		previousCursor = document.body.style.cursor;
		previousUserSelect = document.body.style.userSelect;
		document.body.style.cursor = "grabbing";
		document.body.style.userSelect = "none";
		scrollParent = findScrollParent();
		if (!scrollFrame) scrollFrame = requestAnimationFrame(autoScroll);
		options.onStart?.();
		updateTarget(event.clientX, event.clientY);
	}

	function suppressNextClick(pointerStillDown = false) {
		const remove = () => {
			window.removeEventListener("click", suppress, true);
			window.removeEventListener("pointerup", onRelease, true);
			window.removeEventListener("pointerdown", remove, true);
			window.removeEventListener("blur", remove);
		};
		const suppress = (event: MouseEvent) => {
			event.preventDefault();
			event.stopPropagation();
			remove();
		};
		const onRelease = () => setTimeout(remove, 50);
		window.addEventListener("click", suppress, true);
		window.addEventListener("pointerdown", remove, true);
		window.addEventListener("blur", remove);
		if (pointerStillDown) window.addEventListener("pointerup", onRelease, true);
		else setTimeout(remove, 350);
	}

	function cleanup() {
		if (scrollFrame) cancelAnimationFrame(scrollFrame);
		scrollFrame = 0;
		ghost?.remove();
		ghost = null;
		if (active) {
			document.body.style.cursor = previousCursor;
			document.body.style.userSelect = previousUserSelect;
		}
		window.removeEventListener("pointermove", onPointerMove, true);
		window.removeEventListener("pointerup", onPointerUp, true);
		window.removeEventListener("pointercancel", onPointerCancel, true);
		window.removeEventListener("keydown", onKeydown, true);
		pointerId = null;
		active = false;
		cancelled = false;
		lastTarget = null;
		scrollParent = null;
	}

	function finish(drop: boolean, pointerStillDown = false) {
		const wasActive = active;
		const target = lastTarget;
		if (wasActive) suppressNextClick(pointerStillDown);
		cleanup();
		if (!wasActive) return;
		if (drop) options.onDrop?.(target);
		else options.onCancel?.();
		options.onEnd?.();
	}

	function onPointerMove(event: PointerEvent) {
		if (event.pointerId !== pointerId) return;
		lastX = event.clientX;
		lastY = event.clientY;
		if (!active) {
			const threshold = options.threshold ?? 6;
			if (Math.hypot(event.clientX - startX, event.clientY - startY) < threshold) return;
			activate(event);
		}
		event.preventDefault();
		moveGhost(event.clientX, event.clientY);
		updateTarget(event.clientX, event.clientY);
	}

	function onPointerUp(event: PointerEvent) {
		if (event.pointerId !== pointerId) return;
		if (active && !cancelled) updateTarget(event.clientX, event.clientY);
		finish(active && !cancelled);
	}

	function onPointerCancel(event: PointerEvent) {
		if (event.pointerId !== pointerId) return;
		finish(false);
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key !== "Escape" || !active) return;
		event.preventDefault();
		event.stopPropagation();
		cancelled = true;
		finish(false, true);
	}

	function onPointerDown(event: PointerEvent) {
		if (options.enabled === false || pointerId !== null) return;
		if (event.button !== 0 || event.pointerType === "touch") return;
		const target = event.target instanceof Element ? event.target : null;
		if (target && target !== node && target.closest(options.ignoreSelector ?? DEFAULT_IGNORE)) return;
		pointerId = event.pointerId;
		startX = event.clientX;
		startY = event.clientY;
		lastX = event.clientX;
		lastY = event.clientY;
		active = false;
		cancelled = false;
		window.addEventListener("pointermove", onPointerMove, true);
		window.addEventListener("pointerup", onPointerUp, true);
		window.addEventListener("pointercancel", onPointerCancel, true);
		window.addEventListener("keydown", onKeydown, true);
	}

	const preventNativeDrag = (event: DragEvent) => event.preventDefault();
	node.style.setProperty("-webkit-user-drag", "none");
	node.addEventListener("pointerdown", onPointerDown);
	node.addEventListener("dragstart", preventNativeDrag);

	return {
		update(next: PointerDragOptions) {
			options = next;
		},
		destroy() {
			node.removeEventListener("pointerdown", onPointerDown);
			node.removeEventListener("dragstart", preventNativeDrag);
			if (pointerId !== null && !active) finish(false);
		}
	};
}
