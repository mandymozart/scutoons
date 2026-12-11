// motion.ts (#1214): deck-core's motion and position sensor rules behind live_core.wasm's numeric exports. This file only moves
// numbers across the wasm boundary; the quaternion conversion, fold, ranges and shake cap are deck-core's (sensors.rs).
import type { WasmCore } from './engine.ts';

/** the four f32 answers' shape at the boundary (the source names and order are the generated contract in live-deck) */
export type MotionValues4 = [number, number, number, number];

/** deck-core's motion sensor rules in one live_core.wasm instance. */
export class MotionSensors {
	private readonly core: WasmCore;

	constructor(core: WasmCore) {
		this.core = core;
	}

	private floats4(ptr: number): MotionValues4 {
		const v = new Float32Array(this.core.x.memory.buffer, ptr, 4);
		return [v[0], v[1], v[2], v[3]];
	}

	/** DeviceOrientation alpha/beta/gamma and the screen angle (degrees) → deck-core's phone quaternion x/y/z/w */
	motionOrientation(alpha: number, beta: number, gamma: number, screen: number): MotionValues4 {
		return this.floats4(this.core.x.lc_motion_orientation(alpha, beta, gamma, screen));
	}

	/** acceleration x/y/z and z turn (the core sample's units) → deck-core's tilt.x, tilt.y, turn, accel */
	motionFold(ax: number, ay: number, az: number, rz: number): MotionValues4 {
		return this.floats4(this.core.x.lc_motion_fold(ax, ay, az, rz));
	}

	/** one folded motion:accel value at the adapter's ms → deck-core's rate-capped shake answer */
	motionShake(accel: number, atMs: number): boolean {
		return this.core.x.lc_motion_shake(accel, atMs) !== 0;
	}

	/** a newly connected browser sensor starts deck-core's detector again */
	motionShakeReset(): void {
		this.core.x.lc_motion_shake_reset();
	}

	/** one geolocation fix (degrees, metres) → deck-core's place lat, lon, accuracy; coarse unless `precise` */
	placeFold(lat: number, lon: number, accuracy: number, precise: boolean): [number, number, number] {
		const v = new Float64Array(this.core.x.memory.buffer, this.core.x.lc_place_fold(lat, lon, accuracy, precise ? 1 : 0), 3);
		return [v[0], v[1], v[2]];
	}
}
