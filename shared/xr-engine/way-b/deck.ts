/** The measurement's wasm (deck/space-web way_b.rs), served by the viewer's dev server (viewer/vite/way-b.ts). */

export interface Deck {
	resize(width: number, height: number, ratio: number): Uint32Array;
	picture(video: HTMLVideoElement, count: number, taken: number, now: number): void;
	filled(texture: number, seconds: number): void;
	seen(numbers: Float64Array, now: number): void;
	unseen(now: number): void;
	pose(texture: number, numbers: Float64Array, now: number): void;
	frame(now: number): void;
	mark(name: string, now: number): void;
	event(name: string, now: number): void;
	fact(name: string, value: string): void;
	done(): boolean;
	line(): string;
	report(): string;
}

interface Module {
	default(options: { module_or_path: string }): Promise<{ memory: WebAssembly.Memory }>;
	WayB: { create(mode: string, minutes: number, canvas: HTMLCanvasElement | undefined, prefer: string): Promise<Deck> };
}

const GLUE = '/way-b/space_web.js';

export async function openDeck(mode: string, minutes: number, canvas: HTMLCanvasElement | undefined, prefer: string) {
	const module = (await import(/* @vite-ignore */ GLUE)) as Module;
	const { memory } = await module.default({ module_or_path: '/way-b/space_web_bg.wasm' });
	return { deck: await module.WayB.create(mode, minutes, canvas, prefer), memory };
}

/** the animation frame's own time: what the screen shows, without the work done before in the frame */
export const frameTime = (): number => Number(document.timeline.currentTime ?? performance.now());
