const MAX_WAIT_MS = 4000;
const screens = new WeakMap<HTMLElement, Promise<void>>();

export function firstScreenFor(node: HTMLElement): Promise<void> {
	let screen = screens.get(node);
	if (!screen) {
		screen = afterFirstSlices(node);
		screens.set(node, screen);
	}
	return screen;
}

/** Wait for the first pictures, including video posters whose loop starts after this gate. */
export function afterFirstSlices(node: HTMLElement, count = 2, maxWait = MAX_WAIT_MS): Promise<void> {
	return new Promise((resolve) => {
		const timer = setTimeout(resolve, maxWait);
		requestAnimationFrame(async () => {
			const pictures = [...node.querySelectorAll('.slice')].slice(0, count).map(async (slice) => {
				const media = slice.querySelector<HTMLImageElement | HTMLVideoElement>(
					'.slice-media > img, .blurred > img, .video-box > .frame > :is(video, img)'
				);
				if (media instanceof HTMLImageElement) return media.decode();
				if (!media || media.readyState >= 2) return;
				if (media.poster) {
					const poster = new Image();
					poster.src = media.poster;
					return poster.decode();
				}
				if (!media.getAttribute('src') || media.error) return;
				return new Promise<void>((ready) => {
					media.addEventListener('loadeddata', () => ready(), { once: true });
					media.addEventListener('error', () => ready(), { once: true });
				});
			});
			await Promise.allSettled(pictures);
			// Give the decoded media a frame to paint before starting background work.
			requestAnimationFrame(() => {
				clearTimeout(timer);
				resolve();
			});
		});
	});
}
