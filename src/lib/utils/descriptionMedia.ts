export const YOUTUBE_ID_PATTERN = /^[A-Za-z0-9_-]{11}$/;

export type DescriptionMediaLabels = {
	previewAlt: string;
	playVideo: string;
	demoVideo: string;
	watchInBrowser: string;
	externalEmbed: string;
	openInBrowser: string;
};

const VIDEO_LABEL_PATTERN =
	/^(demo video|vídeo de demonstração|vídeo de demostración|video de demostración|official trailer|trailer|watch the trailer|video|vídeo)$/i;

function stripTags(html: string): string {
	return html
		.replace(/<[^>]*>/g, " ")
		.replace(/&nbsp;/gi, " ")
		.replace(/\s+/g, " ")
		.trim();
}

export function processDescriptionMedia(html: string, labels: DescriptionMediaLabels): string {
	const seenVideos = new Set<string>();
	const seenEmbeds = new Set<string>();

	function videoCard(vid: string): string {
		if (!YOUTUBE_ID_PATTERN.test(vid) || seenVideos.has(vid)) return "";
		seenVideos.add(vid);
		const preview = `https://img.youtube.com/vi/${vid}/hqdefault.jpg`;
		const watchUrl = `https://www.youtube.com/watch?v=${vid}`;
		return `<section class="lux-video-card"><div class="video-player-container lux-video-player" data-video-id="${vid}"><img class="lux-video-thumb" src="${preview}" alt="${labels.previewAlt}" loading="lazy" decoding="async"><button type="button" class="btn-play-video lux-video-play" data-video-id="${vid}" aria-label="${labels.playVideo}"><span aria-hidden="true">▶</span><span>${labels.playVideo}</span></button></div><div class="lux-video-footer"><span>${labels.demoVideo}</span><a class="btn-browser-link" href="${watchUrl}" target="_blank" rel="noopener noreferrer">${labels.watchInBrowser}</a></div></section>`;
	}

	let out = html;
	if (typeof DOMParser !== "undefined" && /<iframe/i.test(out)) {
		const doc = new DOMParser().parseFromString(out, "text/html");
		for (const frame of Array.from(doc.querySelectorAll("iframe"))) {
			const rawUrl = frame.getAttribute("src") ?? "";
			const yt = rawUrl.match(/(?:youtube\.com\/embed\/|youtube-nocookie\.com\/embed\/|youtu\.be\/)([\w-]+)/i);
			let replacement = "";
			if (yt) {
				replacement = videoCard(yt[1]);
			} else {
				try {
					const url = new URL(rawUrl, "https://localhost/");
					if ((url.protocol === "https:" || url.protocol === "http:") && !seenEmbeds.has(url.href)) {
						seenEmbeds.add(url.href);
						const href = url.href.replaceAll("&", "&amp;").replaceAll('"', "&quot;");
						replacement = `<div class="lux-video-card lux-video-external"><p>${labels.externalEmbed}</p><a href="${href}" target="_blank" rel="noopener noreferrer">${labels.openInBrowser}</a></div>`;
					}
				} catch {
					replacement = "";
				}
			}
			const holder = doc.createElement("div");
			holder.innerHTML = replacement;
			frame.replaceWith(...Array.from(holder.childNodes));
		}
		out = doc.body.innerHTML;
	}

	out = out.replace(
		/<a[^>]*href=["'](?:https?:\/\/)?(?:www\.)?(?:youtube\.com\/(?:watch\?v=|embed\/)|youtu\.be\/)([\w-]{11})[^"']*["'][^>]*>([\s\S]*?)<\/a>/gi,
		(match, vid: string, text: string) => {
			if (match.includes("btn-browser-link")) return match;
			const lowerText = String(text || "").toLowerCase();
			const videoLike =
				lowerText.includes("<img") ||
				lowerText.includes("youtube") ||
				lowerText.includes("trailer") ||
				lowerText.includes("vídeo") ||
				lowerText.includes("video") ||
				lowerText.includes("watch") ||
				lowerText.includes("showcase") ||
				lowerText.includes("youtu.be") ||
				stripTags(String(text || "")) === "";
			if (videoLike) return videoCard(vid);
			return `<a href="https://www.youtube.com/watch?v=${vid}" target="_blank" rel="noopener noreferrer" class="text-brand-400 hover:text-brand-300 underline font-bold">${text} ↗</a>`;
		}
	);

	out = out.replace(
		/<img[^>]*src=["'](?:https?:\/\/)?img\.youtube\.com\/vi\/([\w-]{11})\/[^"']*["'][^>]*>/gi,
		(match, vid: string) => (match.includes("lux-video-thumb") ? match : videoCard(vid))
	);

	if (out.includes("lux-video-card")) {
		out = out.replace(/<tr[^>]*>[\s\S]*?<\/tr>/gi, (row) =>
			row.includes("lux-video-card") || !VIDEO_LABEL_PATTERN.test(stripTags(row)) ? row : ""
		);
		out = out.replace(/<p[^>]*>[\s\S]*?<\/p>/gi, (paragraph) =>
			paragraph.includes("lux-video-card") || !VIDEO_LABEL_PATTERN.test(stripTags(paragraph)) ? paragraph : ""
		);
		out = out.replace(/<table[^>]*>[\s\S]*?<\/table>/gi, (table) =>
			table.includes("lux-video-card") || table.includes("<img") || stripTags(table) !== "" ? table : ""
		);
		out = out.replace(/<p[^>]*>(?:\s|&nbsp;|<br\s*\/?>)*<\/p>/gi, "");
	}

	out = out.replace(/<a\s+(?![^>]*\btarget=)([^>]+)>/gi, '<a target="_blank" rel="noopener noreferrer" $1>');

	return out;
}
