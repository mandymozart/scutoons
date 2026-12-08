// GENERATED from deck/core/src/sensors.rs by `npm run generate` (cargo run -p live-core --features codegen --bin codecs-ts) – do not edit.
// The browser's copy of deck-core's motion sensor fold (#1214): typed samples in, the source values and the rate-capped
// shake out. The numbers and rules are the Rust side's; shared/live-deck's motion.test.ts runs the same fixed sample.

export type Vec3 = [number, number, number];
export type Quat = [number, number, number, number];

/** the source address of sideways tilt */
export const MOTION_TILT_X = '@@MOTION_TILT_X@@';
/** the source address of forward/backward tilt */
export const MOTION_TILT_Y = '@@MOTION_TILT_Y@@';
/** the source address of turning around the phone's z axis */
export const MOTION_TURN = '@@MOTION_TURN@@';
/** the source address of acceleration away from gravity */
export const MOTION_ACCEL = '@@MOTION_ACCEL@@';
/** the shake event's source address */
export const MOTION_SHAKE = '@@MOTION_SHAKE@@';

const GRAVITY = @@GRAVITY@@;
const ACCEL_FULL_SCALE = @@ACCEL_FULL_SCALE@@;
const SHAKE_THRESHOLD = @@SHAKE_THRESHOLD@@;
const SHAKE_CAP_MS = @@SHAKE_CAP_MS@@;
const D = Math.PI / 180;
const TAU = Math.PI * 2;

/** one timestamped motion sample in deck-core's channel semantics */
export interface MotionSample {
	/** acceleration x/y/z, m/s², gravity included */
	accel: Vec3;
	/** rotation rate x/y/z, rad/s */
	rotation: Vec3;
	/** phone orientation quaternion x/y/z/w (the fold does not use it yet) */
	orientation: Quat;
	/** the adapter's clock, ms */
	atMs: number;
}

/** the folded values behind the four motion: source addresses */
export interface MotionValues {
	'motion:tilt.x': number;
	'motion:tilt.y': number;
	'motion:turn': number;
	'motion:accel': number;
}

const finite = (v: number | null | undefined) => (typeof v === 'number' && Number.isFinite(v) ? v : 0);
const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));

/** Fold one motion sample into the deck's motion: source values. Non-finite input components read as zero. */
export function foldMotion(sample: MotionSample): MotionValues {
	const [ax, ay, az] = sample.accel.map(finite);
	const magnitude = Math.hypot(ax, ay, az);
	return {
		[MOTION_TILT_X]: clamp(ax / GRAVITY, -1, 1),
		[MOTION_TILT_Y]: clamp(ay / GRAVITY, -1, 1),
		[MOTION_TURN]: clamp(finite(sample.rotation[2]) / TAU, -1, 1),
		[MOTION_ACCEL]: clamp(Math.abs(magnitude - GRAVITY) / ACCEL_FULL_SCALE, 0, 1)
	};
}

/** a rate-capped shake detector over folded acceleration: a burst is one event; another spike inside the cap is none */
export class ShakeDetector {
	private lastAtMs: number | undefined;

	constructor(readonly capMs = SHAKE_CAP_MS) {}

	/** fold `sample` and return whether it is a shake event now */
	push(sample: MotionSample): boolean {
		if (!Number.isFinite(sample.atMs) || foldMotion(sample)[MOTION_ACCEL] < SHAKE_THRESHOLD) return false;
		if (this.lastAtMs !== undefined && sample.atMs - this.lastAtMs < this.capMs) return false;
		this.lastAtMs = sample.atMs;
		return true;
	}

	reset() {
		this.lastAtMs = undefined;
	}
}

/** a · b */
function qMul(a: Quat, b: Quat): Quat {
	const [ax, ay, az, aw] = a,
		[bx, by, bz, bw] = b;
	return [ax * bw + aw * bx + ay * bz - az * by, ay * bw + aw * by + az * bx - ax * bz, az * bw + aw * bz + ax * by - ay * bx, aw * bw - ax * bx - ay * by - az * bz];
}

function qAxisAngle(axis: Vec3, angle: number): Quat {
	const s = Math.sin(angle / 2);
	return [axis[0] * s, axis[1] * s, axis[2] * s, Math.cos(angle / 2)];
}

/** Euler angles (rad) in the YXZ order the browser's DeviceOrientation conversion uses */
function qEulerYXZ(x: number, y: number, z: number): Quat {
	const [c1, c2, c3] = [Math.cos(x / 2), Math.cos(y / 2), Math.cos(z / 2)];
	const [s1, s2, s3] = [Math.sin(x / 2), Math.sin(y / 2), Math.sin(z / 2)];
	return [s1 * c2 * c3 + c1 * s2 * s3, c1 * s2 * c3 - s1 * c2 * s3, c1 * c2 * s3 - s1 * s2 * c3, c1 * c2 * c3 + s1 * s2 * s3];
}

/** DeviceOrientationEvent alpha/beta/gamma (degrees) and the screen angle → the phone orientation quaternion x/y/z/w.
 *  This is the phone orientation, not the handheld camera's pose. Non-finite angles read as zero. */
export function orientationQuat(alpha: number, beta: number, gamma: number, screen = 0): Quat {
	const q = qEulerYXZ(finite(beta) * D, finite(alpha) * D, -finite(gamma) * D);
	return qMul(q, qAxisAngle([0, 0, 1], -finite(screen) * D));
}
