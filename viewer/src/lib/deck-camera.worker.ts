// deck-camera.worker.ts (#1215 U4): the live deck's camera tracker worker – the shared body (camera-tracker.ts) runs
// off the page so a frame never blocks the deck. U5 brings the face model and its licence line; until then this model
// answers no face, and the tracker still posts a sample per frame for the frame's own movement and brightness.
import { runCameraTrackerWorker, type CameraModel, type TrackerScope } from '@scutoons/live-deck/camera-tracker';

const cameraModel: CameraModel = { detect: () => null };

runCameraTrackerWorker(self as unknown as TrackerScope, cameraModel);
