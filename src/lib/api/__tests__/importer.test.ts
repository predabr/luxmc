import { describe, expect, it, vi } from "vitest";

vi.mock("../client", () => ({ api: { invoke: vi.fn() } }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

import { classifyDropPaths, isDropImportRoute, uniqueInstanceName } from "../importer";

describe("classifyDropPaths", () => {
	it("aceita exatamente uma pasta", () => {
		expect(classifyDropPaths(["/home/pedro/instancias/ATM9"])).toEqual({
			kind: "single",
			path: "/home/pedro/instancias/ATM9"
		});
	});

	it("rejeita drop vazio e drop com vários itens", () => {
		expect(classifyDropPaths([])).toEqual({ kind: "empty" });
		expect(classifyDropPaths(["/a", "/b"])).toEqual({ kind: "multiple", count: 2 });
	});

	it("ignora caminhos em branco", () => {
		expect(classifyDropPaths(["  "])).toEqual({ kind: "empty" });
		expect(classifyDropPaths(["", "/a"])).toEqual({ kind: "single", path: "/a" });
	});
});

describe("isDropImportRoute", () => {
	it("ativa na home e na biblioteca de instâncias", () => {
		expect(isDropImportRoute("/")).toBe(true);
		expect(isDropImportRoute("/instances")).toBe(true);
		expect(isDropImportRoute("/instances/")).toBe(true);
	});

	it("não sequestra o drop de mods do detalhe nem outras telas", () => {
		expect(isDropImportRoute("/instances/abc")).toBe(false);
		expect(isDropImportRoute("/mods")).toBe(false);
		expect(isDropImportRoute("/friends")).toBe(false);
	});
});

describe("uniqueInstanceName", () => {
	it("mantém o nome quando não há colisão", () => {
		expect(uniqueInstanceName("ATM9", ["Vanilla"])).toBe("ATM9");
	});

	it("sugere sufixo numerado sem sobrescrever instância existente", () => {
		expect(uniqueInstanceName("ATM9", ["atm9"])).toBe("ATM9 (2)");
		expect(uniqueInstanceName("ATM9", ["ATM9", "ATM9 (2)"])).toBe("ATM9 (3)");
	});

	it("usa nome padrão para nome vazio", () => {
		expect(uniqueInstanceName("   ", [])).toBe("Instância importada");
	});
});
