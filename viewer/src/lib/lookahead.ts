// Browser proximity and byte limits apply to the scene steps prepared by the sequence core.
import { getContext, setContext } from 'svelte';
import { pickQualityVariant, type Slice, type MediaQuality } from '@scutoons/content';
import { dataBudget, estimateImageBytes } from '$lib/data-budget.svelte.ts';
import { toonUrl } from '$lib/utils/cdn.ts';

const PREPARED = Symbol('prepared reader scenes');
let firstScreen = Promise.resolve();
const fetched = new Set<string>();

export function setFirstScreen(screen: Promise<void>): () => void {
	firstScreen = screen;
	return () => {
		if (firstScreen === screen) firstScreen = Promise.resolve();
	};
}

export function whenFirstScreen(): Promise<void> {
	return firstScreen;
}

export function atIdle(fn: () => void): void {
	if (typeof requestIdleCallback === 'function') requestIdleCallback(fn, { timeout: 1500 });
	else setTimeout(fn, 200);
}

export function sliceImage(slice: Slice, toon: string | undefined, level: MediaQuality | null): string {
	const path = level ? pickQualityVariant({ src: slice.image, variants: slice.imageVariants }, level) : slice.image;
	return toonUrl(toon, path);
}

export function sliceSounds(slice: Slice, blurred: boolean) {
	return {
		tracks: (slice.audio?.music?.tracks ?? []).filter((track) => track.volume > 0).map((track) => track.id),
		samples: blurred ? [] : (slice.audio?.audio?.samples ?? []).map((sample) => sample.id)
	};
}

export function prepareImage(url: string, width: number, height: number) {
	if (!url || fetched.has(url) || !dataBudget.spend(estimateImageBytes(width, height))) return;
	fetched.add(url);
	const img = new Image();
	img.decoding = 'async';
	img.fetchPriority = 'low';
	img.src = url;
}

export function setPreparedScenes(read: () => ReadonlySet<string>) {
	setContext(PREPARED, read);
}

export function getPreparedScenes() {
	return getContext<(() => ReadonlySet<string>) | undefined>(PREPARED);
}

type Sounds = ReturnType<typeof sliceSounds>;
interface SliceMedia {
	prepared: () => boolean;
	image: () => string;
	width: () => number;
	height: () => number;
	audio: () => Sounds;
	want?: (sounds: Sounds) => void;
}

const observers = new Map<number, IntersectionObserver>();
const nearby = new WeakMap<Element, Map<number, () => void>>();

function observeNear(node: Element, screens: number, prepare: () => void): () => void {
	if (typeof IntersectionObserver === 'undefined') return () => {};
	let observer = observers.get(screens);
	if (!observer) {
		const below = Math.round(screens * 100);
		const beside = Math.round(Math.min(screens, 2) * 100);
		observer = new IntersectionObserver((entries) => {
			for (const { target, isIntersecting } of entries) {
				const run = nearby.get(target)?.get(screens);
				if (!isIntersecting || !run) continue;
				observer!.unobserve(target);
				run();
			}
		}, { rootMargin: `0px ${beside}% ${below}% ${beside}%` });
		observers.set(screens, observer);
	}
	const callbacks = nearby.get(node) ?? new Map<number, () => void>();
	nearby.set(node, callbacks);
	callbacks.set(screens, prepare);
	observer.observe(node);
	return () => {
		callbacks.delete(screens);
		observer.unobserve(node);
	};
}

export function observeSliceMedia(target: SliceMedia) {
	return (node: Element) => {
		const policy = dataBudget.policy;
		const prepared = target.prepared();
		let gone = false;
		let audioRequested = false;
		const wantAudio = () => {
			if (audioRequested || !target.want) return;
			audioRequested = true;
			const sounds = target.audio();
			if (sounds.tracks.length || sounds.samples.length) target.want(sounds);
		};
		const prepareImageAtIdle = () => void whenFirstScreen().then(() => atIdle(() => {
			if (!gone) prepareImage(target.image(), target.width(), target.height());
		}));
		const stop: (() => void)[] = [];

		// Demand still works on the lowest data tier and while the core loads.
		if (target.want) stop.push(observeNear(node, 0, wantAudio));
		if (prepared) {
			if (policy.imageScreens > 0 && policy.imageScreens === policy.audioScreens) {
				stop.push(observeNear(node, policy.imageScreens, () => { wantAudio(); prepareImageAtIdle(); }));
			} else {
				if (target.want && policy.budget > 0) stop.push(observeNear(node, policy.audioScreens, wantAudio));
				if (policy.imageScreens > 0) stop.push(observeNear(node, policy.imageScreens, prepareImageAtIdle));
			}
		}
		return () => {
			gone = true;
			stop.forEach((release) => release());
		};
	};
}

export function observeChapterEnd(node: Element, prepare: () => void) {
	const { imageScreens } = dataBudget.policy;
	if (imageScreens <= 0) return;
	let gone = false;
	const stop = observeNear(node, imageScreens, () => atIdle(() => {
		if (!gone) prepare();
	}));
	return () => {
		gone = true;
		stop();
	};
}
