import { api } from "./client";

export type TelemetryEvent = "launch_failed" | "game_crashed";

export type TelemetryCategory =
	| "authentication"
	| "network_dns"
	| "network_refused"
	| "network_mod_mismatch"
	| "mod_conflict"
	| "out_of_memory"
	| "jvm_option"
	| "java_version"
	| "missing_dependency"
	| "driver_issue"
	| "version_mismatch"
	| "unknown";

export function categorizeLaunchError(error: unknown): TelemetryCategory {
	const message = String(error).toLowerCase();
	if (/outofmemory|out of memory|heap space|sem memória|falta de memória/.test(message)) return "out_of_memory";
	if (/class file version|java (version|\d+|incompat|required|não encontr)|unsupportedclassversion|versão do java/.test(message)) return "java_version";
	if (/\b401\b|\b403\b|unauthorized|authentication|token expir|sessão expir|não autorizado/.test(message)) return "authentication";
	if (/dns|name resolution|unknown host|getaddrinfo/.test(message)) return "network_dns";
	if (/connection refused|timed out|timeout|network|rede|conexão recusada|tempo esgotado/.test(message)) return "network_refused";
	if (/missing depend|dependência ausente|requires .* which is missing/.test(message)) return "missing_dependency";
	if (/mod conflict|conflito de mod|duplicate mod|mixin.*fail/.test(message)) return "mod_conflict";
	if (/opengl|vulkan|driver|gpu/.test(message)) return "driver_issue";
	if (/version mismatch|versão incompatível|incompatible version/.test(message)) return "version_mismatch";
	if (/jvm|unrecognized vm option|invalid.*argument.*java/.test(message)) return "jvm_option";
	return "unknown";
}

export async function reportTelemetry(event: TelemetryEvent, category: string): Promise<void> {
	try {
		await api.invoke("telemetry_report", { event, category });
	} catch {
	}
}
