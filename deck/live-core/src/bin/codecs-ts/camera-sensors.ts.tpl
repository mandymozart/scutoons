// GENERATED from deck/core/src/sensors.rs by `npm run generate` (cargo run -p live-core --features codegen --bin codecs-ts) – do not edit.
// The browser's contract for deck-core's camera sensor samples (#1215): the 52 blendshape names in the tracker model's
// order, the source addresses and the wire order only. The fold and the blink detector run in deck-core through
// live_core.wasm; no rule is copied here.

/** the 52 blendshape names in the tracker model's tensor order (`neutral` first, no `tongueOut`) */
export const FACE_NAMES = [@@FACE_NAMES@@] as const;
/** the 52 `face:` source addresses in the model's tensor order (the wire order of the blendshape coefficients) */
export const FACE_ADDRESSES = [@@FACE_ADDRESSES@@] as const;

/** the blendshape index of a closed left eye (`eyeBlinkLeft`) */
export const FACE_EYE_BLINK_LEFT = @@FACE_EYE_BLINK_LEFT@@;
/** the blendshape index of a closed right eye (`eyeBlinkRight`) */
export const FACE_EYE_BLINK_RIGHT = @@FACE_EYE_BLINK_RIGHT@@;
/** the blendshape index of an open jaw (`jawOpen`) */
export const FACE_JAW_OPEN = @@FACE_JAW_OPEN@@;

/** a head angle of this many radians reads as 1 in a `face:` pose value (a right angle) */
export const HEAD_ANGLE_FULL_SCALE = @@HEAD_ANGLE_FULL_SCALE@@;
/** at or above this blendshape value an `eyeBlink*` eye is closed */
export const BLINK_THRESHOLD = @@BLINK_THRESHOLD@@;
/** at most one blink in this many milliseconds */
export const BLINK_CAP_MS = @@BLINK_CAP_MS@@;

/** the source address of the head's yaw (a turn left/right), −1 … 1 at `HEAD_ANGLE_FULL_SCALE` */
export const FACE_YAW = '@@FACE_YAW@@';
/** the source address of the head's pitch (a nod down/up), −1 … 1 at `HEAD_ANGLE_FULL_SCALE` */
export const FACE_PITCH = '@@FACE_PITCH@@';
/** the source address of the head's roll (a tilt left/right), −1 … 1 at `HEAD_ANGLE_FULL_SCALE` */
export const FACE_ROLL = '@@FACE_ROLL@@';
/** the source address of the frame's movement energy, 0 at rest … 1 */
export const FRAME_MOTION = '@@FRAME_MOTION@@';
/** the source address of the moving content's centroid x, 0 … 1 across the frame */
export const FRAME_X = '@@FRAME_X@@';
/** the source address of the moving content's centroid y, 0 … 1 down the frame */
export const FRAME_Y = '@@FRAME_Y@@';
/** the source address of the frame's mean luma, 0 dark … 1 bright */
export const FRAME_LUMA = '@@FRAME_LUMA@@';

/** the four `camera.motion` values' addresses in wire order (deck-core `CAMERA_MOTION_ORDER`) */
export const CAMERA_MOTION_ORDER = [@@CAMERA_MOTION_ORDER@@] as const;

/** every camera channel in wire order at live-core's wasm boundary: the 52 blendshapes, yaw, pitch and roll, then the four frame values (deck-core `CAMERA_FACE_ORDER` + `CAMERA_MOTION_ORDER`) */
export const CAMERA_VALUE_ORDER = [@@CAMERA_VALUE_ORDER@@] as const;

/** one timestamped camera sample in deck-core's channel semantics (deck-core `CameraSample`) */
export interface CameraSample {
	/** the 52 blendshape coefficients 0 … 1 in `FACE_NAMES` order */
	shapes: readonly number[];
	/** the head's yaw, pitch and roll, radians (the fold normalises a right angle to 1) */
	yaw: number;
	pitch: number;
	roll: number;
	/** the frame's movement energy 0 … 1 */
	energy: number;
	/** the moving content's centroid x y across and down the frame 0 … 1 */
	centroid: [number, number];
	/** the frame's mean luma 0 … 1 */
	luma: number;
	/** the adapter's clock, ms */
	atMs: number;
}

/** the folded values behind the camera source addresses */
export type CameraValues = Record<(typeof CAMERA_VALUE_ORDER)[number], number>;
