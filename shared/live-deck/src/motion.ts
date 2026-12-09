// motion.ts (#1214 U2): DeviceMotion and DeviceOrientation for the browser deck. Only the browser adapter lives here:
// events become timestamped raw samples in deck-core's sensor semantics. The orientation quaternion, the fold and the
// shake detector run in deck-core through live_core.wasm; the generated contract in motion-sensors.ts carries only the
// source names and their wire order. U3's prompt gate is motion-start.ts; mappings and feeding the values are later units / the core's.
import {
	MOTION_ACCEL,
	MOTION_SHAKE,
	MOTION_TILT_X,
	MOTION_TILT_Y,
	MOTION_TURN,
	MOTION_VALUE_ORDER,
	type MotionSample,
	type MotionValues,
	type Quat,
	type Vec3
} from './motion-sensors.ts';

export { MOTION_ACCEL, MOTION_SHAKE, MOTION_TILT_X, MOTION_TILT_Y, MOTION_TURN, MOTION_VALUE_ORDER };
export type { MotionSample, MotionValues, Quat, Vec3 };

const D = Math.PI / 180;

/** one motion event for the deck: the raw sample, deck-core's folded values and whether deck-core rates this sample as the shake */
export interface MotionReading {
	sample: MotionSample;
	values: MotionValues;
	shake: boolean;
}

/** the sensor calls deck-core exports through live_core.wasm (all rules and numbers are the core's) */
export interface MotionCore {
	motionOrientation(alpha: number, beta: number, gamma: number, screen: number): Quat;
	motionFold(ax: number, ay: number, az: number, rz: number): [number, number, number, number];
	motionShake(accel: number, atMs: number): boolean;
	motionShakeReset(): void;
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

/** the browser's motion permission question, where it has one (iOS); a test hands in its own answer */
export type AskMotion = () => Promise<string>;

/** the browser pieces the bridge needs (the page's globals; a test hands in its own, never `window`) */
export interface MotionEnv {
	addEventListener(type: MotionEventKind, fn: (e: MotionEventLike) => void): void;
	removeEventListener(type: MotionEventKind, fn: (e: MotionEventLike) => void): void;
	now(): number;
	/** the screen's angle (°); 0 where the browser does not say */
	screenAngle(): number;
	/** iOS' permission question, asked on the Start tap; absent where the browser does not ask */
	askMotion?: AskMotion;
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

const number = (v: number | null | undefined) => (typeof v === 'number' ? v : NaN);
const vector = (v: VectorLike | null | undefined): Vec3 => [number(v?.x), number(v?.y), number(v?.z)];

export interface MotionLink {
	close(): void;
}

/** Listen to the phone's motion sensors and hand every DeviceMotion event on as one reading. motion-start.ts asks the permission before calling this. */
export function connectMotion(onReading: (reading: MotionReading) => void, core: MotionCore, env: MotionEnv = browserMotionEnv()): MotionLink {
	let orientation = core.motionOrientation(0, 0, 0, 0);
	core.motionShakeReset();
	const onOrientation = (e: MotionEventLike) => {
		const o = e as DeviceOrientationLike;
		orientation = core.motionOrientation(number(o.alpha), number(o.beta), number(o.gamma), env.screenAngle());
	};
	const onMotion = (e: MotionEventLike) => {
		const rate = (e as DeviceMotionLike).rotationRate;
		const motion = e as DeviceMotionLike;
		const sample: MotionSample = {
			accel: vector(motion.accelerationIncludingGravity),
			// DeviceMotion's rate names are alpha around z, beta around x, gamma around y (degrees/s); the core sample takes x/y/z rad/s.
			rotation: [number(rate?.beta) * D, number(rate?.gamma) * D, number(rate?.alpha) * D],
			orientation,
			atMs: typeof motion.timeStamp === 'number' && Number.isFinite(motion.timeStamp) ? motion.timeStamp : env.now()
		};
		const folded = core.motionFold(sample.accel[0], sample.accel[1], sample.accel[2], sample.rotation[2]);
		const values: MotionValues = {} as MotionValues;
		for (let i = 0; i < MOTION_VALUE_ORDER.length; i++) values[MOTION_VALUE_ORDER[i]] = folded[i];
		onReading({ sample, values, shake: core.motionShake(values[MOTION_ACCEL], sample.atMs) });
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
