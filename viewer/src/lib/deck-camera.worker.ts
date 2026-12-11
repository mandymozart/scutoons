// deck-camera.worker.ts (#1215 U4/U5): the live deck's camera tracker worker – the shared body (camera-tracker.ts) runs
// off the page so a frame never blocks the deck. U5's face model is MediaPipe Face Landmarker, loaded from our own
// static files on the first frame (viewer/static/models/face_landmarker, scripts/fetch-face-model.mjs); a DEV browser
// check sets the worker's `__scutoonsFakeFace` so it drives faces without downloading the model. The worker is classic
// (no `type: 'module'`): tasks-vision's wasm loader installs `ModuleFactory` through `importScripts`.
import { runCameraTrackerWorker, type FaceFeatures, type TrackerScope } from '@scutoons/live-deck/camera-tracker';
import { faceModel } from '@scutoons/live-deck/camera-model';

/** the model file and the tasks-vision wasm beside it, on our own static files (never a third-party CDN at run time) */
const MODEL_URL = '/models/face_landmarker/face_landmarker.task';
const WASM_BASE = '/models/face_landmarker/wasm';

runCameraTrackerWorker(
	self as unknown as TrackerScope,
	faceModel({
		modelUrl: MODEL_URL,
		wasmBase: WASM_BASE,
		fake: import.meta.env.DEV ? () => (globalThis as { __scutoonsFakeFace?: FaceFeatures[] }).__scutoonsFakeFace : undefined
	})
);
