// GENERATED from deck/core/src/sensors.rs by `npm run generate` (cargo run -p live-core --features codegen --bin codecs-ts) – do not edit.
// The browser's contract for deck-core's motion sensor samples (#1214): the source addresses and the wire order only.
// The quaternion conversion, the fold and the shake detector run in deck-core through live_core.wasm; no rule is copied here.

export type Vec3 = [number, number, number];
export type Quat = [number, number, number, number];

/** the source address of sideways tilt */
export const MOTION_TILT_X = 'motion:tilt.x';
/** the source address of forward/backward tilt */
export const MOTION_TILT_Y = 'motion:tilt.y';
/** the source address of turning around the phone's z axis */
export const MOTION_TURN = 'motion:turn';
/** the source address of acceleration away from gravity */
export const MOTION_ACCEL = 'motion:accel';
/** the shake event's source address */
export const MOTION_SHAKE = 'motion:shake';

/** the folded values' order at live-core's wasm boundary (deck-core `MOTION_VALUE_ORDER`) */
export const MOTION_VALUE_ORDER = [MOTION_TILT_X, MOTION_TILT_Y, MOTION_TURN, MOTION_ACCEL] as const;

/** one timestamped motion sample in deck-core's channel semantics */
export interface MotionSample {
	/** acceleration x/y/z, m/s², gravity included */
	accel: Vec3;
	/** rotation rate x/y/z, rad/s */
	rotation: Vec3;
	/** phone orientation quaternion x/y/z/w, converted by deck-core */
	orientation: Quat;
	/** the adapter's clock, ms */
	atMs: number;
}

/** the folded values behind the four motion source addresses */
export type MotionValues = Record<(typeof MOTION_VALUE_ORDER)[number], number>;
