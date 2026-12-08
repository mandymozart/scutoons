// motion.ts (#1214 U2): DeviceMotion and DeviceOrientation for the browser deck. Only the browser adapter lives here:
// events become timestamped samples in deck-core's sensor semantics; the fold and shake rule are the generated core
// contract in motion-fold.ts (#1214, deck-core sensors.rs). The prompt, whether a canvas needs the sensor and mappings
// are later units / the core's.
import {
	foldMotion,
	MOTION_ACCEL,
	MOTION_SHAKE,
	MOTION_TILT_X,
	MOTION_TILT_Y,
	MOTION_TURN,
	orientationQuat,
	ShakeDetector,
	type MotionSample,
	type MotionValues,
	type Quat,
	type Vec3
} from './motion-fold.ts';

export { MOTION_ACCEL, MOTION_SHAKE, MOTION_TILT_X, MOTION_TILT_Y, MOTION_TURN };
export type { MotionSample, MotionValues, Quat, Vec3 };

const D = Math.PI / 180;

/** one motion event for the deck: the raw sample, U1's folded values and whether this sample is the rate-capped shake */
export interface MotionReading {
	sample: MotionSample;
	values: MotionValues;
	shake: boolean;
}

interface VectorLike {
	x?: number | null;
	y?: number | null;
	z?: number | null;
}

/** the parts of DeviceMotionEvent this adapter reads (a test hands in a literal) */
export interface DeviceMotionLike {
	accelerationIncludingGravity?: VectorLike | null;
	rotationRate?: { alpha?: number | null; beta?: number | null; gamma?: number | null } | null;
	timeStamp?: number;
}

/** the parts of DeviceOrientationEvent this adapter reads */
export interface DeviceOrientationLike {
	alpha?: number | null;
	beta?: number | null;
	gamma?: number | null;
}

export type MotionEventKind = 'devicemotion' | 'deviceorientation';
export type MotionEventLike = DeviceMotionLike | DeviceOrientationLike;

/** the browser pieces the bridge needs (the page's globals; a test hands in its own, never `window`) */
export interface MotionEnv {
	addEventListener(type: MotionEventKind, fn: (e: MotionEventLike) => void): void;
	removeEventListener(type: MotionEventKind, fn: (e: MotionEventLike) => void): void;
	now(): number;
	/** the screen's angle (°); 0 where the browser does not say */
	screenAngle(): number;
}

/** DeviceMotion is the motion source's minimum: orientation alone has no acceleration and therefore no shake. */
export const motionSupported = (scope: unknown = globalThis) =>
	typeof (scope as { DeviceMotionEvent?: unknown } | undefined)?.DeviceMotionEvent === 'function';

/** the page's motion environment. Reading `globalThis` here keeps module import side-effect free; tests inject MotionEnv. */
export function browserMotionEnv(): MotionEnv {
	const g = globalThis as unknown as {
		addEventListener(type: string, fn: EventListener): void;
		removeEventListener(type: string, fn: EventListener): void;
		screen?: { orientation?: { angle?: number } };
	};
	return {
		addEventListener: (type, fn) => g.addEventListener(type, fn as EventListener),
		removeEventListener: (type, fn) => g.removeEventListener(type, fn as EventListener),
		now: () => performance.now(),
		screenAngle: () => g.screen?.orientation?.angle ?? 0
	};
}

const finite = (v: number | null | undefined) => (typeof v === 'number' && Number.isFinite(v) ? v : 0);
const vector = (v: VectorLike | null | undefined): Vec3 => [finite(v?.x), finite(v?.y), finite(v?.z)];

export interface MotionLink {
	close(): void;
}

/** Listen to the phone's motion sensors and hand every DeviceMotion event on as one reading. U3 asks the permission before calling this. */
export function connectMotion(onReading: (reading: MotionReading) => void, env: MotionEnv = browserMotionEnv()): MotionLink {
	let orientation: Quat = [0, 0, 0, 1];
	const shakes = new ShakeDetector();
	const onOrientation = (e: MotionEventLike) => {
		const o = e as DeviceOrientationLike;
		orientation = orientationQuat(finite(o.alpha), finite(o.beta), finite(o.gamma), env.screenAngle());
	};
	const onMotion = (e: MotionEventLike) => {
		const rate = (e as DeviceMotionLike).rotationRate;
		const motion = e as DeviceMotionLike;
		const sample: MotionSample = {
			accel: vector(motion.accelerationIncludingGravity),
			// DeviceMotion's rate names are alpha around z, beta around x, gamma around y (degrees/s); the core takes x/y/z rad/s.
			rotation: [finite(rate?.beta) * D, finite(rate?.gamma) * D, finite(rate?.alpha) * D],
			orientation,
			atMs: typeof motion.timeStamp === 'number' && Number.isFinite(motion.timeStamp) ? motion.timeStamp : env.now()
		};
		onReading({ sample, values: foldMotion(sample), shake: shakes.push(sample) });
	};
	env.addEventListener('deviceorientation', onOrientation);
	env.addEventListener('devicemotion', onMotion);
	return {
		close() {
			env.removeEventListener('deviceorientation', onOrientation);
			env.removeEventListener('devicemotion', onMotion);
		}
	};
}
