// camera-tracker.ts (#1215 U4): the camera tracker's worker body. The page hands over one ImageBitmap per frame
// (camera-worker.ts); this file measures the frame's movement and brightness, runs the platform's face model, and posts
// one CameraSample per frame for camera-input.ts to fold through deck-core. No rule lives here: deck-core's fold_camera
// clamps, its head-angle scale and its blink detector are the decisions, so a sample is only numbers in the core's
// channel order. U5 brings the model and its licence line; until then the entry's model answers null.
import { FACE_NAMES, type CameraSample } from './camera-sensors.ts';

/** what the face model answers for one frame: the 52 blendshape coefficients in the model's order and the head in radians */
export interface FaceFeatures { shapes: readonly number[]; yaw: number; pitch: number; roll: number }
/** the platform's tracker (U5's face model in the real worker; a literal in a test) */
export interface CameraModel { detect(frame: ImageBitmap): FaceFeatures | null | Promise<FaceFeatures | null> }
/** the frame analysis a sample carries: deck-core's `frame:` values before its fold clamps them */
export interface FrameAnalysis { energy: number; centroid: [number, number]; luma: number }
/** one frame from the page: the bitmap (transferred) and the page's clock */
export interface FrameMessage { type: 'frame'; frame: ImageBitmap; atMs: number }
/** the page has closed the deck: release the queued frame and stop */
export interface CloseMessage { type: 'close' }
export type TrackerIn = FrameMessage | CloseMessage;
/** the worker's answers: one core-shaped sample per frame, a word on a failed frame, the close's receipt */
export type TrackerOut = { type: 'sample'; sample: CameraSample } | { type: 'error'; error: string } | { type: 'closed' };
/** the worker's own global (a test hands in a literal scope, never `self`) */
export interface TrackerScope { onmessage: ((ev: { data: TrackerIn }) => void) | null; postMessage(message: TrackerOut): void }

/** the luma grid's width: the adapter's measurement size, not a deck rule */
export const GRID_W = 32;
/** the luma grid's height */
export const GRID_H = 24;
const REST_CENTROID: [number, number] = [0.5, 0.5];

/** the frame analysis from two luma grids (0 … 1 each): the mean brightness, the mean movement and where it moved */
export function analyseGrid(luma: ArrayLike<number>, previous: ArrayLike<number> | null): FrameAnalysis {
	let sum = 0;
	let moved = 0;
	let wx = 0;
	let wy = 0;
	for (let y = 0; y < GRID_H; y++) {
		for (let x = 0; x < GRID_W; x++) {
			const i = y * GRID_W + x;
			const v = luma[i] ?? 0;
			sum += v;
			if (previous) {
				const d = Math.abs(v - previous[i]);
				moved += d;
				wx += d * (x + 0.5);
				wy += d * (y + 0.5);
			}
		}
	}
	const cells = GRID_W * GRID_H;
	const centroid: [number, number] = moved > 0 ? [wx / moved / GRID_W, wy / moved / GRID_H] : REST_CENTROID;
	return { energy: previous ? moved / cells : 0, centroid, luma: sum / cells };
}

/** one frame's luma grid: the bitmap drawn small and read once; null where the worker has no 2D canvas */
export async function gridOf(frame: ImageBitmap): Promise<Float32Array | null> {
	if (typeof OffscreenCanvas === 'undefined') return null;
	const canvas = new OffscreenCanvas(GRID_W, GRID_H);
	const context = canvas.getContext('2d', { willReadFrequently: true });
	if (!context) return null;
	context.drawImage(frame, 0, 0, GRID_W, GRID_H);
	const { data } = context.getImageData(0, 0, GRID_W, GRID_H);
	const grid = new Float32Array(GRID_W * GRID_H);
	const full = 255 * 3;
	for (let i = 0; i < grid.length; i++) grid[i] = (data[i * 4] + data[i * 4 + 1] + data[i * 4 + 2]) / full;
	return grid;
}

/** the sample the core folds: a missing face reads as zeros, so the frame's own values keep moving */
function sampleOf(face: FaceFeatures | null, analysis: FrameAnalysis, atMs: number): CameraSample {
	return {
		shapes: face?.shapes ?? new Array<number>(FACE_NAMES.length).fill(0),
		yaw: face?.yaw ?? 0,
		pitch: face?.pitch ?? 0,
		roll: face?.roll ?? 0,
		energy: analysis.energy,
		centroid: analysis.centroid,
		luma: analysis.luma,
		atMs
	};
}

/** release a frame the moment it is no longer needed: nothing keeps a bitmap after its sample */
function release(frame: ImageBitmap): void {
	const close = (frame as { close?: () => void }).close;
	if (typeof close === 'function') close.call(frame);
}

/** The tracker worker's loop: one frame at a time (a frame that lands while one runs is dropped, latest wins, A10);
 *  every frame is released after its sample, and a close releases the queued one and posts nothing more. */
export class CameraTracker {
	private busy = false;
	private closed = false;
	private previous: Float32Array | null = null;

	constructor(
		private readonly scope: TrackerScope,
		private readonly model: CameraModel,
		private readonly read: (frame: ImageBitmap) => Promise<Float32Array | null> = gridOf
	) {}

	/** handle one message; resolves when this frame is done and never rejects (the scope gets an `error` instead) */
	async handle(message: TrackerIn): Promise<void> {
		if (message.type === 'close') {
			this.closed = true;
			this.scope.postMessage({ type: 'closed' });
			return;
		}
		if (this.closed || this.busy) {
			release(message.frame);
			return;
		}
		this.busy = true;
		try {
			const grid = await this.read(message.frame);
			const analysis: FrameAnalysis = grid ? analyseGrid(grid, this.previous) : { energy: 0, centroid: REST_CENTROID, luma: 0 };
			this.previous = grid;
			const face = await this.model.detect(message.frame);
			if (this.closed) return;
			this.scope.postMessage({ type: 'sample', sample: sampleOf(face, analysis, message.atMs) });
		} catch (e) {
			if (!this.closed) this.scope.postMessage({ type: 'error', error: String((e as Error)?.message ?? e) });
		} finally {
			release(message.frame);
			this.busy = false;
		}
	}
}

/** wire a worker's global to the body (the viewer's worker entry calls this with `self` and U5's model) */
export function runCameraTrackerWorker(scope: TrackerScope, model: CameraModel): void {
	const tracker = new CameraTracker(scope, model);
	scope.onmessage = (ev) => void tracker.handle(ev.data);
}
