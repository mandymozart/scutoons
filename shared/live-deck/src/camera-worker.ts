// camera-worker.ts (#1215 U4): the camera tracker's page side. At the Start tap's grant the gate hands over the
// stream; this file takes one ImageBitmap per tick at the rate the model can keep, hands it to the tracker worker
// (camera-tracker.ts, off the page) and passes the worker's samples to camera-input.ts. Nothing here blocks a frame:
// a grab still in flight means the tick is skipped (latest wins, A10); a close stops the timer, the capture and the
// worker. The gate that opens the stream is camera-start.ts (U3); the frames' model is U5's.
import type { CameraSample } from './camera-sensors.ts';
import type { CameraStream } from './camera-start.ts';
import type { CameraEnv } from './camera-input.ts';
import type { TrackerIn, TrackerOut } from './camera-tracker.ts';

/** the page's side of a tracker worker (`Worker` in the browser; a literal in a test) */
export interface CameraWorkerLike {
	onmessage: ((ev: MessageEvent) => void) | null;
	postMessage(message: TrackerIn, transfer: Transferable[]): void;
	terminate(): void;
}

/** where one frame comes from (the silent video element in the browser; a literal in a test) */
export interface CameraCapture {
	grab(): Promise<ImageBitmap | null>;
	close(): void;
}

export interface CameraWorkerOptions {
	/** the tracker worker the frames go to */
	worker: CameraWorkerLike;
	/** where the frames come from; default: a video element over the stream's media */
	capture?: (stream: CameraStream) => CameraCapture;
	/** the tick's scheduler; a test passes one it drives, default: a timer at FRAME_MS */
	every?: (tick: () => void) => () => void;
	/** the page's clock for a sample's `atMs` */
	now?: () => number;
}

/** the tracker's rate: the model's frame rate, not the video's (15 a second until U5 measures the model) */
export const FRAME_MS = 1000 / 15;

/** the browser's frames: a silent video element over the stream, one bitmap per grab (no media: no frame) */
export function videoCapture(stream: CameraStream): CameraCapture {
	const media = stream.media as MediaStream | null | undefined;
	const video = document.createElement('video');
	video.muted = true;
	video.playsInline = true;
	video.srcObject = media ?? null;
	const playing = video.play();
	return {
		async grab() {
			try {
				await playing;
			} catch {
				return null;
			}
			return video.readyState >= 2 ? createImageBitmap(video) : null;
		},
		close() {
			video.pause();
			video.srcObject = null;
		}
	};
}

/** One camera tracker for the gate's seam: frames at the model's rate, the worker's samples to `onSample`, and one
 *  close for the timer, the capture and the worker. */
export function cameraWorkerEnv(stream: CameraStream, options: CameraWorkerOptions): CameraEnv {
	const capture = (options.capture ?? videoCapture)(stream);
	// U14: `performance.now` detached from `performance` throws `Illegal invocation` in the browser, and this is the tick's
	// default clock – so the default is a call, not the method (the tests' `now` hid it; a real page did not)
	const now = options.now ?? (() => performance.now());
	const handlers: ((sample: CameraSample) => void)[] = [];
	let closed = false;
	let busy = false;
	let timer: ReturnType<typeof setInterval> | null = null;
	let cancel: (() => void) | null = null;
	options.worker.onmessage = (ev) => {
		const message = ev.data as TrackerOut;
		if (message.type !== 'sample') return;
		for (const handler of handlers) handler(message.sample);
	};
	const tick = async () => {
		if (closed || busy) return;
		busy = true;
		try {
			const frame = await capture.grab();
			if (!frame) return;
			if (closed) {
				frame.close();
				return;
			}
			options.worker.postMessage({ type: 'frame', frame, atMs: now() }, [frame]);
		} catch {
			// a grab that failed is no frame; the next tick asks again
		} finally {
			busy = false;
		}
	};
	if (options.every) cancel = options.every(tick);
	else timer = setInterval(tick, FRAME_MS);
	return {
		onSample(handler) {
			handlers.push(handler);
			return () => {
				const i = handlers.indexOf(handler);
				if (i >= 0) handlers.splice(i, 1);
			};
		},
		close() {
			if (closed) return;
			closed = true;
			if (timer !== null) clearInterval(timer);
			cancel?.();
			capture.close();
			options.worker.terminate();
			handlers.length = 0;
		}
	};
}

/** the gate's `tracker`: a fresh worker per start (the page passes `() => new Worker(new URL('./deck-camera.worker.ts',
 *  import.meta.url))` – classic, not `type: 'module'`, because tasks-vision's wasm loader installs a global via
 *  `importScripts`), closed with the deck */
export function cameraTracker(makeWorker: () => CameraWorkerLike, options: Omit<CameraWorkerOptions, 'worker'> = {}) {
	return (stream: CameraStream): CameraEnv => cameraWorkerEnv(stream, { ...options, worker: makeWorker() });
}
