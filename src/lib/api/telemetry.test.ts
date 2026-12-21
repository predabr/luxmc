import { beforeEach, expect, it, vi } from "vitest";
const mocks = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("./client", () => ({ api: { invoke: mocks.invoke } }));
import { categorizeLaunchError, reportTelemetry } from "./telemetry";

beforeEach(() => vi.clearAllMocks());

it("maps launch failures to a fixed category without keeping the message", () => {
	expect(categorizeLaunchError(new Error("401 Unauthorized token=secret"))).toBe("authentication");
	expect(categorizeLaunchError(new Error("DNS lookup failed for host"))).toBe("network_dns");
	expect(categorizeLaunchError(new Error("Java 21 required, found Java 8"))).toBe("java_version");
	expect(categorizeLaunchError(new Error("OutOfMemoryError: Java heap space"))).toBe("out_of_memory");
	expect(categorizeLaunchError(new Error("/home/someone/secret/path exploded"))).toBe("unknown");
});

it("sends only the event and category, and never throws", async () => {
	mocks.invoke.mockRejectedValue(new Error("offline"));
	await expect(reportTelemetry("launch_failed", "unknown")).resolves.toBeUndefined();
	expect(mocks.invoke).toHaveBeenCalledWith("telemetry_report", { event: "launch_failed", category: "unknown" });
});
