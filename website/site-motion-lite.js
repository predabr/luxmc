const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const hasCinematic = Boolean(document.querySelector('script[src*="cinematic.js"]'));

if (!hasCinematic) {
	const targets = () => {
		const nodes = document.querySelectorAll(
			'main section > .container > h2, main section > .container > .section-tag, .project-card, .plan-card, .download-card, .feature-strip article, .party-card, .portal-card, .account-story'
		);
		return [...nodes].filter((node) => !node.classList.contains('js-enter'));
	};

	const observer = new IntersectionObserver(
		(entries) => {
			for (const entry of entries) {
				if (!entry.isIntersecting) continue;
				entry.target.classList.add('in-view');
				observer.unobserve(entry.target);
			}
		},
		{ rootMargin: '0px 0px -6% 0px', threshold: 0.06 }
	);

	const prepare = () => {
		if (reduced.matches) return;
		for (const node of targets()) {
			if (node.getBoundingClientRect().top < innerHeight * 0.94) {
				node.classList.add('js-enter', 'in-view');
			} else {
				node.classList.add('js-enter');
				observer.observe(node);
			}
		}
	};

	if (document.readyState === 'loading') {
		document.addEventListener('DOMContentLoaded', prepare, { once: true });
	} else {
		prepare();
	}

	reduced.addEventListener('change', () => {
		for (const node of document.querySelectorAll('.js-enter')) {
			node.classList.toggle('in-view', true);
		}
	});
}
