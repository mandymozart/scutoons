// camera.ts (#1215 U2): deck-core's camera sensor rules behind live_core.wasm's numeric exports. This file only moves
// numbers across the wasm boundary; the fold, the ranges and the blink cap are deck-core's (sensors.rs). The 52 blendshape
// coefficients go in as the inbox's first 208 bytes (little-endian f32 – the boundary's array channel, written with a
// DataView so no alignment is assumed); the answer's order is the generated contract's `CAMERA_VALUE_ORDER` (live-deck).
import type { WasmCore } from './engine.ts';

/** the 59 f32 answers' shape at the boundary: the 55 `camera:face` values then the four `frame:` ones */
export type CameraValueList = number[];

/** deck-core's camera sensor rules in one live_core.wasm instance. */
export class CameraSensors {
	private readonly core: WasmCore;

	constructor(core: WasmCore) {
		this.core = core;
	}

	/** the inbox's first 208 bytes as the 52 blendshape coefficients, little-endian f32 (a DataView: no alignment is assumed) */
	private putShapes(shapes: readonly number[]): void {
		const bytes = this.core.inbox(52 * 4);
		const view = new DataView(bytes.buffer, bytes.byteOffset, 52 * 4);
		for (let i = 0; i < 52; i++) {
			const value = shapes[i];
			view.setFloat32(i * 4, typeof value === 'number' ? value : 0, true);
		}
	}

	private floats(ptr: number, len: number): CameraValueList {
		return Array.from(new Float32Array(this.core.x.memory.buffer, ptr, len));
	}

	/** one camera sample – the 52 blendshape coefficients, the head pose (radians) and the frame analysis – → deck-core's 59 values */
	cameraFold(shapes: readonly number[], yaw: number, pitch: number, roll: number, energy: number, cx: number, cy: number, luma: number): CameraValueList {
		this.putShapes(shapes);
		return this.floats(this.core.x.lc_camera_fold(yaw, pitch, roll, energy, cx, cy, luma), 59);
	}

	/** deck-core's blink detector over one sample's blendshapes at the adapter's ms: one closed burst is one blink, the cap refuses the next */
	cameraBlink(shapes: readonly number[], atMs: number): boolean {
		this.putShapes(shapes);
		return this.core.x.lc_camera_blink(atMs) !== 0;
	}
}
