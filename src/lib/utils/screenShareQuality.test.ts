import { describe, expect, it } from "vitest";
import {
	competitiveScreenFps,
	effectiveNativeCapture,
	estimateRefreshRateHz,
	fpsOptionsForRefresh,
	RelayScreenPacer,
	resolveScreenSenderBitrate,
	screenAutoBitrate,
	screenDegradationPreference,
	screenJpegQuality,
	type ScreenShareQualitySettings
} from "./screenShareQuality";

const hd60: ScreenShareQualitySettings = {
	fps: 60,
	resolution: "1080p",
	bitrate: "auto",
	contentHint: "motion"
};

describe("screen share sender bitrate", () => {
	it("keeps the default 1080p60 auto bitrate well below the old 9.75 Mbps", () => {
		expect(screenAutoBitrate("1080p", 60)).toBe(5_625_000);
		expect(screenAutoBitrate("720p", 60)).toBe(3_500_000);
		expect(screenAutoBitrate("1080p", 30)).toBe(4_500_000);
	});

	it("scales auto bitrate for 144/165/240 fps", () => {
		expect(screenAutoBitrate("720p", 120)).toBe(4_480_000);
		expect(screenAutoBitrate("720p", 144)).toBe(5_180_000);
		expect(screenAutoBitrate("720p", 165)).toBe(5_740_000);
		expect(screenAutoBitrate("720p", 240)).toBe(7_280_000);
		expect(screenAutoBitrate("1080p", 240)).toBe(11_700_000);
	});

	it("splits a total upload budget across mesh peers instead of multiplying it", () => {
		expect(resolveScreenSenderBitrate(hd60, 1)).toBe(5_625_000);
		expect(resolveScreenSenderBitrate(hd60, 3)).toBe(3_333_333);
		expect(resolveScreenSenderBitrate(hd60, 10)).toBe(1_200_000);
		expect(resolveScreenSenderBitrate({ ...hd60, bitrate: "10000" }, 2)).toBe(8_000_000);
	});

	it("lets motion content shed resolution before framerate, detail keeps resolution", () => {
		expect(screenDegradationPreference("motion")).toBe("maintain-framerate");
		expect(screenDegradationPreference("detail")).toBe("maintain-resolution");
	});

	it("maps bitrate presets to JPEG quality below the old hardcoded 86/88", () => {
		expect(screenJpegQuality(hd60)).toBe(66);
		expect(screenJpegQuality({ ...hd60, contentHint: "detail" })).toBe(74);
		expect(screenJpegQuality({ ...hd60, bitrate: "1500" })).toBe(54);
		expect(screenJpegQuality({ ...hd60, bitrate: "10000" })).toBe(78);
	});
});

describe("effective native capture", () => {
	it("caps capture at 720p60 when only relay viewers are watching", () => {
		expect(
			effectiveNativeCapture({ w: 1920, h: 1080 }, 240, {
				hasP2pPeer: false,
				hasRelayOnlyPeer: true
			})
		).toEqual({ w: 1280, h: 720, fps: 60 });
	});

	it("keeps full settings when a P2P peer is connected", () => {
		expect(
			effectiveNativeCapture({ w: 1920, h: 1080 }, 60, {
				hasP2pPeer: true,
				hasRelayOnlyPeer: true
			})
		).toEqual({ w: 1920, h: 1080, fps: 60 });
	});
});

describe("relay screen pacer", () => {
	it("paces JPEG frames by byte budget instead of flooding the relay at capture fps", () => {
		const pacer = new RelayScreenPacer();
		expect(pacer.shouldSend(0, 120_000, 0)).toBe(true);
		pacer.noteSent(0, 120_000);
		expect(pacer.shouldSend(16, 120_000, 0)).toBe(false);
		expect(pacer.shouldSend(100, 120_000, 0)).toBe(false);
		expect(pacer.shouldSend(200, 120_000, 0)).toBe(true);
	});

	it("allows small frames at up to 60 fps through the relay pacer", () => {
		const pacer = new RelayScreenPacer();
		expect(pacer.shouldSend(0, 10_000, 0)).toBe(true);
		pacer.noteSent(0, 10_000);
		expect(pacer.shouldSend(16, 10_000, 0)).toBe(false);
		expect(pacer.shouldSend(17, 10_000, 0)).toBe(true);
	});

	it("rejects frames above the relay size cap", () => {
		const pacer = new RelayScreenPacer();
		expect(pacer.shouldSend(0, 245_001, 0)).toBe(false);
		expect(pacer.shouldSend(0, 245_000, 0)).toBe(true);
	});

	it("backs the budget off when the socket buffer grows and recovers slowly", () => {
		const pacer = new RelayScreenPacer();
		expect(pacer.shouldSend(0, 60_000, 400_000)).toBe(false);
		expect(pacer.currentBudgetBps).toBe(3_000_000);
		expect(pacer.shouldSend(100, 60_000, 400_000)).toBe(false);
		expect(pacer.currentBudgetBps).toBe(3_000_000);
		expect(pacer.shouldSend(600, 60_000, 400_000)).toBe(false);
		expect(pacer.currentBudgetBps).toBe(1_800_000);
		expect(pacer.shouldSend(5000, 60_000, 0)).toBe(true);
		expect(pacer.currentBudgetBps).toBe(2_070_000);
	});
});

describe("display refresh rate", () => {
	const deltas = (hz: number, count = 40) => Array.from({ length: count }, () => 1000 / hz);

	it("estimates and snaps common refresh rates from frame deltas", () => {
		expect(estimateRefreshRateHz(deltas(60))).toBe(60);
		expect(estimateRefreshRateHz(deltas(144))).toBe(144);
		expect(estimateRefreshRateHz(deltas(165))).toBe(165);
		expect(estimateRefreshRateHz(deltas(240))).toBe(240);
	});

	it("caps detection at 240 Hz and ignores outliers and short samples", () => {
		expect(estimateRefreshRateHz(deltas(360))).toBe(240);
		expect(estimateRefreshRateHz([...deltas(144, 39), 500, 0])).toBe(144);
		expect(estimateRefreshRateHz(deltas(144, 5))).toBeNull();
		expect(estimateRefreshRateHz([])).toBeNull();
	});

	it("filters fps options by the monitor, keeping the current selection visible", () => {
		expect(fpsOptionsForRefresh(60, 60)).toEqual([15, 30, 60]);
		expect(fpsOptionsForRefresh(144, 60)).toEqual([15, 30, 60, 120, 144]);
		expect(fpsOptionsForRefresh(240, 60)).toEqual([15, 30, 60, 120, 144, 165, 240]);
		expect(fpsOptionsForRefresh(60, 240)).toEqual([15, 30, 60, 240]);
		expect(fpsOptionsForRefresh(null, 60)).toEqual([15, 30, 60, 120, 144, 165, 240]);
	});

	it("picks the competitive fps from the monitor refresh, floored at 120", () => {
		expect(competitiveScreenFps(240)).toBe(240);
		expect(competitiveScreenFps(165)).toBe(165);
		expect(competitiveScreenFps(144)).toBe(144);
		expect(competitiveScreenFps(120)).toBe(120);
		expect(competitiveScreenFps(60)).toBe(120);
		expect(competitiveScreenFps(null)).toBe(120);
	});
});
