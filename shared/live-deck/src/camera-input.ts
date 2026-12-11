// camera-input.ts (#1215 U2): the browser camera source's bridge to deck-core. The tracker runs in a worker and hands
// 55-number samples (the 52 blendshapes, then yaw, pitch and roll); the fold, the ranges and the blink cap are deck-core's
// through live_core.wasm, and the generated contract in camera-sensors.ts carries the addresses and the wire order only.
// The Start tap's gate is camera-start.ts (U3) and the frames' tracker is camera-worker.ts (U4); this file owns neither.
import { CAMERA_VALUE_ORDER, type CameraSample, type CameraValues } from './camera-sensors.ts';

/** one camera sample for the deck: the sample, deck-core's values and whether deck-core rates it as a blink */
export interface CameraReading {
	sample: CameraSample;
	values: CameraValues;
	blink: boolean;
}

/** the camera calls deck-core exports through live_core.wasm (all rules and numbers are the core's) */
export interface CameraCore {
	cameraFold(shapes: readonly number[], yaw: number, pitch: number, roll: number, energy: number, cx: number, cy: number, luma: number): number[];
	cameraBlink(shapes: readonly number[], atMs: number): boolean;
}

/** where the tracker's samples come from: the page's worker (U4) in the browser, a literal in a test – never `window` here */
export interface CameraEnv {
	/** hand every sample the tracker produced to `handler`; the returned function stops it */
	onSample(handler: (sample: CameraSample) => void): () => void;
	/** stop the tracker itself (its worker, its capture); the stream's stop is the start gate's */
	close?(): void;
}

export interface CameraInputLink {
	close(): void;
}

/** The camera source's minimum: `getUserMedia`, the only way a frame ever reaches the tracker. Reading the caller's scope
 *  keeps module import side-effect free; tests pass their own, never the browser. */
export const cameraSupported = (scope: unknown = globalThis) => {
	const nav = (scope as { navigator?: { mediaDevices?: { getUserMedia?: unknown } } } | undefined)?.navigator;
	return typeof nav?.mediaDevices?.getUserMedia === 'function';
};

/** Fold every sample the environment hands over: deck-core's 59 values in the generated contract's order, its blink answer,
 *  and the sample itself. The tracker's permission and its worker are the start gate's (U3). */
export function connectCamera(onReading: (reading: CameraReading) => void, core: CameraCore, env: CameraEnv): CameraInputLink {
	const stop = env.onSample((sample) => {
		const folded = core.cameraFold(sample.shapes, sample.yaw, sample.pitch, sample.roll, sample.energy, sample.centroid[0], sample.centroid[1], sample.luma);
		const values = {} as CameraValues;
		for (let i = 0; i < CAMERA_VALUE_ORDER.length; i++) values[CAMERA_VALUE_ORDER[i]] = folded[i];
		onReading({ sample, values, blink: core.cameraBlink(sample.shapes, sample.atMs) });
	});
	return { close: () => { stop(); env.close?.(); } };
}
