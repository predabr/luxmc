import { describe, expect, it, vi, afterEach } from "vitest";
import { readFileSync } from "node:fs";
import { pointerDrag } from "./pointerDrag";
import { cssDropPosition, isPointInRect, jarDropPaths, dropSignature, isDuplicateDrop } from "$lib/utils/nativeDrop";

function pointer(type: string, x: number, y: number, init: PointerEventInit = {}): PointerEvent {
	return new PointerEvent(type, { bubbles: true, cancelable: true, button: 0, pointerId: 1, pointerType: "mouse", clientX: x, clientY: y, ...init });
}

function setup(options: Parameters<typeof pointerDrag>[1]) {
	document.body.innerHTML = `<div id="card"><button id="inner" type="button">play</button><span id="label">ATM9</span></div><div id="folder" data-library-folder="Modpacks"></div>`;
	const card = document.getElementById("card")!;
	const folder = document.getElementById("folder")!;
	document.elementFromPoint = vi.fn((x: number) => (x > 100 ? folder : card)) as typeof document.elementFromPoint;
	const action = pointerDrag(card, options);
	return { card, folder, action };
}

afterEach(() => {
	document.body.innerHTML = "";
	vi.restoreAllMocks();
});

describe("pointerDrag", () => {
	it("arrasta com pointer events e solta no alvo, sem HTML5 drag", () => {
		const onStart = vi.fn();
		const onOver = vi.fn();
		const onDrop = vi.fn();
		const onEnd = vi.fn();
		const { card, folder, action } = setup({ targetSelector: "[data-library-folder]", onStart, onOver, onDrop, onEnd });

		card.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointermove", 12, 11));
		expect(onStart).not.toHaveBeenCalled();
		window.dispatchEvent(pointer("pointermove", 150, 40));
		expect(onStart).toHaveBeenCalledTimes(1);
		expect(onOver).toHaveBeenCalledWith(folder);
		expect(document.querySelector("[data-pointer-drag-ghost]")).not.toBeNull();
		window.dispatchEvent(pointer("pointerup", 150, 40));
		expect(onDrop).toHaveBeenCalledWith(folder);
		expect(onEnd).toHaveBeenCalledTimes(1);
		expect(document.querySelector("[data-pointer-drag-ghost]")).toBeNull();
		action.destroy();
	});

	it("clique simples continua clique: sem start, sem suprimir click", () => {
		const onStart = vi.fn();
		const onDrop = vi.fn();
		const click = vi.fn();
		const { card, action } = setup({ targetSelector: "[data-library-folder]", onStart, onDrop });
		card.addEventListener("click", click);
		card.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointerup", 11, 10));
		card.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
		expect(onStart).not.toHaveBeenCalled();
		expect(onDrop).not.toHaveBeenCalled();
		expect(click).toHaveBeenCalledTimes(1);
		action.destroy();
	});

	it("suprime o click depois do drop para não abrir instância/pasta", () => {
		const click = vi.fn();
		const { card, action } = setup({ targetSelector: "[data-library-folder]", onDrop: vi.fn() });
		card.addEventListener("click", click);
		card.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		window.dispatchEvent(pointer("pointerup", 150, 40));
		card.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
		expect(click).not.toHaveBeenCalled();
		card.dispatchEvent(new MouseEvent("click", { bubbles: true, cancelable: true }));
		expect(click).toHaveBeenCalledTimes(1);
		action.destroy();
	});

	it("não começa drag a partir de botão interno nem com botão direito/toque", () => {
		const onStart = vi.fn();
		const { card, action } = setup({ targetSelector: "[data-library-folder]", onStart, onDrop: vi.fn() });
		document.getElementById("inner")!.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		window.dispatchEvent(pointer("pointerup", 150, 40));
		card.dispatchEvent(pointer("pointerdown", 10, 10, { button: 2 }));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		window.dispatchEvent(pointer("pointerup", 150, 40));
		card.dispatchEvent(pointer("pointerdown", 10, 10, { pointerType: "touch" }));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		window.dispatchEvent(pointer("pointerup", 150, 40));
		expect(onStart).not.toHaveBeenCalled();
		action.destroy();
	});

	it("Escape cancela sem drop e limpa o ghost", () => {
		const onDrop = vi.fn();
		const onCancel = vi.fn();
		const onEnd = vi.fn();
		const { card, action } = setup({ targetSelector: "[data-library-folder]", onDrop, onCancel, onEnd });
		card.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
		window.dispatchEvent(pointer("pointerup", 150, 40));
		expect(onCancel).toHaveBeenCalledTimes(1);
		expect(onDrop).not.toHaveBeenCalled();
		expect(onEnd).toHaveBeenCalledTimes(1);
		expect(document.querySelector("[data-pointer-drag-ghost]")).toBeNull();
		action.destroy();
	});

	it("continua o drag se o card de origem desmontar (lista virtualizada)", () => {
		const onDrop = vi.fn();
		const { card, folder, action } = setup({ targetSelector: "[data-library-folder]", onDrop });
		card.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		action.destroy();
		card.remove();
		window.dispatchEvent(pointer("pointerup", 150, 40));
		expect(onDrop).toHaveBeenCalledWith(folder);
		expect(document.querySelector("[data-pointer-drag-ghost]")).toBeNull();
	});

	it("respeita enabled=false e update()", () => {
		const onStart = vi.fn();
		const { card, action } = setup({ enabled: false, targetSelector: "[data-library-folder]", onStart, onDrop: vi.fn() });
		card.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		window.dispatchEvent(pointer("pointerup", 150, 40));
		expect(onStart).not.toHaveBeenCalled();
		action.update({ enabled: true, targetSelector: "[data-library-folder]", onStart, onDrop: vi.fn() });
		card.dispatchEvent(pointer("pointerdown", 10, 10));
		window.dispatchEvent(pointer("pointermove", 150, 40));
		window.dispatchEvent(pointer("pointerup", 150, 40));
		expect(onStart).toHaveBeenCalledTimes(1);
		action.destroy();
	});
});

describe("nativeDrop", () => {
	it("converte posição física do Windows para CSS e mantém Linux/macOS", () => {
		expect(cssDropPosition({ x: 300, y: 200 }, true, 1.5)).toEqual({ x: 200, y: 200 / 1.5 });
		expect(cssDropPosition({ x: 300, y: 200 }, false, 1.5)).toEqual({ x: 300, y: 200 });
		expect(cssDropPosition({ x: 300, y: 200 }, true, 0)).toEqual({ x: 300, y: 200 });
	});

	it("testa ponto dentro da zona de drop", () => {
		const rect = { left: 10, top: 20, right: 110, bottom: 120 };
		expect(isPointInRect({ x: 10, y: 20 }, rect)).toBe(true);
		expect(isPointInRect({ x: 111, y: 60 }, rect)).toBe(false);
		expect(isPointInRect({ x: 60, y: 121 }, rect)).toBe(false);
	});

	it("filtra só .jar de caminhos Windows e Linux", () => {
		expect(jarDropPaths(["C:\\mods\\a.JAR", "C:\\mods\\b.zip", "/home/x/c.jar", ""])).toEqual(["C:\\mods\\a.JAR", "/home/x/c.jar"]);
	});

	it("deduplica o mesmo drop nativo+HTML5 em janela curta", () => {
		const sig = dropSignature(["C:\\mods\\b.jar", "C:\\mods\\a.jar"]);
		expect(sig).toBe(dropSignature(["/tmp/a.jar", "/tmp/b.jar"]));
		expect(isDuplicateDrop({ signature: sig, at: 1000 }, sig, 2500)).toBe(true);
		expect(isDuplicateDrop({ signature: sig, at: 1000 }, sig, 5000)).toBe(false);
		expect(isDuplicateDrop(null, sig, 1000)).toBe(false);
	});

	it("dragDropEnabled ligado também no Windows para importar pasta arrastando", () => {
		const base = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"));
		const windows = JSON.parse(readFileSync("src-tauri/tauri.windows.conf.json", "utf8"));
		expect(base.app.windows[0].dragDropEnabled).toBe(true);
		expect(windows.app.windows[0].dragDropEnabled).toBe(true);
	});
});
