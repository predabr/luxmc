import { describe, expect, it } from "vitest";
import { processDescriptionMedia, type DescriptionMediaLabels } from "./descriptionMedia";

const labels: DescriptionMediaLabels = {
	previewAlt: "Video preview",
	playVideo: "Play in launcher",
	demoVideo: "Demo video",
	watchInBrowser: "Watch in browser",
	externalEmbed: "This embedded content cannot be played here.",
	openInBrowser: "Open in browser"
};

const count = (html: string, needle: string) => html.split(needle).length - 1;

describe("processDescriptionMedia", () => {
	it("keeps a single card when the same video is embedded and linked in a table", () => {
		const html = [
			'<iframe src="https://www.youtube.com/embed/abcdefghijk"></iframe>',
			'<table><tbody><tr><td>Demo video</td><td><a href="https://www.youtube.com/watch?v=abcdefghijk"><img src="https://img.youtube.com/vi/abcdefghijk/hqdefault.jpg" alt="Demo video"></a></td></tr></tbody></table>',
			"<p>Real description text.</p>"
		].join("");
		const out = processDescriptionMedia(html, labels);
		expect(count(out, "lux-video-card")).toBe(1);
		expect(count(out, "Play in launcher")).toBe(2);
		expect(count(out, "Demo video")).toBe(1);
		expect(count(out, "Watch in browser")).toBe(1);
		expect(out).not.toContain("<table");
		expect(out).toContain("Real description text.");
	});

	it("keeps two different videos", () => {
		const html =
			'<iframe src="https://www.youtube.com/embed/abcdefghijk"></iframe><a href="https://youtu.be/lmnopqrstuv">Watch the trailer</a>';
		const out = processDescriptionMedia(html, labels);
		expect(count(out, "lux-video-card")).toBe(2);
		expect(out).toContain("abcdefghijk");
		expect(out).toContain("lmnopqrstuv");
	});

	it("turns a lone thumbnail into one card and drops its duplicate", () => {
		const html =
			'<img src="https://img.youtube.com/vi/abcdefghijk/maxresdefault.jpg"><img src="https://img.youtube.com/vi/abcdefghijk/hqdefault.jpg">';
		const out = processDescriptionMedia(html, labels);
		expect(count(out, "lux-video-card")).toBe(1);
	});

	it("deduplicates repeated external embeds", () => {
		const html =
			'<iframe src="https://player.example.com/embed/1"></iframe><iframe src="https://player.example.com/embed/1"></iframe>';
		const out = processDescriptionMedia(html, labels);
		expect(count(out, "lux-video-external")).toBe(1);
	});

	it("leaves ordinary content untouched apart from link targets", () => {
		const html = '<p>Demo video</p><p>See <a href="https://example.com">the wiki</a>.</p>';
		const out = processDescriptionMedia(html, labels);
		expect(out).toContain("<p>Demo video</p>");
		expect(out).toContain('target="_blank"');
	});
});
