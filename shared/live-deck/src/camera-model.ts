// camera-model.ts (#1215 U5): the real face tracker behind U4's CameraModel. MediaPipe Face Landmarker runs in the
// tracker worker; the model file and tasks-vision's wasm are our own static files (viewer/static/models/face_landmarker,
// scripts/fetch-face-model.mjs), never a third-party CDN at run time. The model's licence and version sit beside it
// (LICENSE, VERSION) and the attributions page names it (G3). TS moves numbers only: a tracker result becomes
// deck-core's FaceFeatures, no rule and no clamp live here.
import type { CameraModel, FaceFeatures } from './camera-tracker.ts';
import { FACE_NAMES } from './camera-sensors.ts';

/** one blendshape category a tracker answers (MediaPipe's `faceBlendshapes[0].categories` shape) */
export interface BlendshapeCategory {
	categoryName: string;
	score: number;
}
/** a head-pose matrix a tracker answers (MediaPipe's `facialTransformationMatrixes[0]`, column-major 4×4) */
export interface FaceMatrix {
	data: readonly number[];
}
/** a tracker's answer for one frame, in the two parts this adapter reads */
export interface FaceResult {
	faceBlendshapes?: readonly { categories: readonly BlendshapeCategory[] }[];
	facialTransformationMatrixes?: readonly FaceMatrix[];
}
/** the platform's face tracker (MediaPipe's FaceLandmarker; a literal in a test) */
export interface FaceTracker {
	detect(image: ImageBitmap): FaceResult;
}

export interface FaceModelOptions {
	/** the model file on our own static files (`/models/face_landmarker/face_landmarker.task`) */
	modelUrl: string;
	/** the directory holding tasks-vision's wasm loader and binary, self-hosted beside the model */
	wasmBase: string;
	/** DEV only: the browser checks' frames in order instead of a model download (the worker's `__scutoonsFakeFace`) */
	fake?: () => readonly FaceFeatures[] | null | undefined;
}

/** the model spells the neutral bias `_neutral`, the deck spells it `neutral`; that is the one name translated */
function faceIndex(name: string): number {
	const deck = name.startsWith('_') ? name.slice(1) : name;
	return FACE_NAMES.indexOf(deck as (typeof FACE_NAMES)[number]);
}

/** one tracker result in deck-core's order: the 52 coefficients by name and the head's yaw/pitch/roll in radians */
export function faceFeaturesOf(result: FaceResult): FaceFeatures {
	const shapes = new Array<number>(FACE_NAMES.length).fill(0);
	for (const category of result.faceBlendshapes?.[0]?.categories ?? []) {
		const index = faceIndex(category.categoryName);
		if (index >= 0 && Number.isFinite(category.score)) shapes[index] = category.score;
	}
	return { shapes, ...anglesOf(result.facialTransformationMatrixes?.[0]?.data) };
}

/** yaw/pitch/roll from the column-major rotation (three's YXZ Euler: `yaw = atan2(m13, m33)` etc.); no matrix reads a still head */
function anglesOf(m: readonly number[] | undefined): { yaw: number; pitch: number; roll: number } {
	if (!m || m.length < 16) return { yaw: 0, pitch: 0, roll: 0 };
	// a rotation's r12 can drift a hair past ±1 in float; asin then reads NaN, which deck-core's fold reads as 0
	return { yaw: Math.atan2(m[8], m[10]), pitch: Math.asin(-m[9]), roll: Math.atan2(m[1], m[5]) };
}

/** the tracker worker's model: the dev fake's frames first, else the real Face Landmarker loaded on the first frame */
export function faceModel(options: FaceModelOptions): CameraModel {
	let tracker: Promise<FaceTracker> | null = null;
	let frame = 0;
	return {
		async detect(image) {
			const fake = options.fake?.();
			if (fake) return fake[Math.min(frame++, fake.length - 1)] ?? null;
			const model = await (tracker ??= loadTracker(options));
			return faceFeaturesOf(model.detect(image));
		}
	};
}

/** MediaPipe loaded only when a frame needs it (never at page load, never for the dev fake). Its wasm loader is a
 *  classic script that installs `ModuleFactory`; a worker must be classic (no `type: 'module'`) for it to run. */
async function loadTracker(options: FaceModelOptions): Promise<FaceTracker> {
	const { FilesetResolver, FaceLandmarker } = await import('@mediapipe/tasks-vision');
	const wasm = await FilesetResolver.forVisionTasks(options.wasmBase);
	// the default delegate is the processor's; a worker has no WebGL stage to hand the model
	return FaceLandmarker.createFromOptions(wasm, {
		baseOptions: { modelAssetPath: options.modelUrl },
		runningMode: 'IMAGE',
		numFaces: 1,
		outputFaceBlendshapes: true,
		outputFacialTransformationMatrixes: true
	});
}
