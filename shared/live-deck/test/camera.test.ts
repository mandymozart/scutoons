// camera.test.ts (#1215 U2): the browser camera source's bridge on a fake env – a fixed 55-number face sample, a head pose
// and a frame analysis become deck-core U1's values through the real live_core.wasm; no browser window, camera or tracker is
// touched. The bridge's lifecycle and its order are checked on a fake core too, so they hold even without the wasm.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { WasmCore } from '../../live-core/src/engine.ts';
import { CameraSensors } from '../../live-core/src/camera.ts';
import { wasmPath } from '../../live-core/scripts/wasm.ts';
import {
	BLINK_CAP_MS,
	CAMERA_VALUE_ORDER,
	FACE_ADDRESSES,
	FACE_EYE_BLINK_LEFT,
	FACE_EYE_BLINK_RIGHT,
	FACE_JAW_OPEN,
	FACE_NAMES,
	FACE_PITCH,
	FACE_ROLL,
	FACE_YAW,
	FRAME_LUMA,
	FRAME_MOTION,
	FRAME_X,
	FRAME_Y,
	type CameraSample
} from '../src/camera-sensors.ts';
import { cameraSupported, connectCamera, type CameraCore, type CameraEnv, type CameraReading } from '../src/camera-input.ts';

const path = wasmPath();
const skip = existsSync(path) ? false : 'live_core.wasm is not built – npm run build:wasm -w shared/live-core';

const close = (a: number, b: number, label: string) => assert.ok(Math.abs(a - b) < 1e-6, `${label}: ${a} != ${b}`);

function fakeEnv() {
	const handlers: ((sample: CameraSample) => void)[] = [];
	const env: CameraEnv = {
		onSample(handler) {
			handlers.push(handler);
			return () => {
				const i = handlers.indexOf(handler);
				if (i >= 0) handlers.splice(i, 1);
			};
		}
	};
	return {
		env,
		handlers,
		sample(s: CameraSample) {
			for (const handler of [...handlers]) handler(s);
		}
	};
}

/** a fixed 55-number face sample: the 52 blendshapes in the model's order, then yaw, pitch and roll */
function faceSample(atMs: number, jaw: number, blink: number): CameraSample {
	const shapes = FACE_NAMES.map(() => 0);
	shapes[FACE_JAW_OPEN] = jaw;
	shapes[FACE_EYE_BLINK_LEFT] = blink;
	shapes[FACE_EYE_BLINK_RIGHT] = blink;
	return { shapes, yaw: Math.PI / 4, pitch: -Math.PI / 8, roll: 0, energy: 0, centroid: [0, 0], luma: 0, atMs };
}

test('camera support is a capability the caller passes in, never a window lookup in the test', () => {
	assert.equal(cameraSupported({ navigator: { mediaDevices: { getUserMedia() {} } } }), true);
	assert.equal(cameraSupported({}), false);
	assert.equal(cameraSupported({ navigator: { mediaDevices: {} } }), false);
});

test('the bridge hands the core 52 shapes and its answers back in the contract order, and a close lets the tracker go', () => {
	const fake = fakeEnv();
	const seen: CameraReading[] = [];
	const calls: string[] = [];
	const core: CameraCore = {
		cameraFold: (shapes, yaw, pitch, roll, energy, cx, cy, luma) => {
			calls.push(`fold ${shapes.length} ${yaw} ${pitch} ${roll} ${energy} ${cx} ${cy} ${luma}`);
			return CAMERA_VALUE_ORDER.map((_, i) => i);
		},
		cameraBlink: (shapes, atMs) => {
			calls.push(`blink ${shapes.length} ${atMs}`);
			return atMs > 1000;
		}
	};
	assert.equal(CAMERA_VALUE_ORDER.length, 59, 'the contract is the 55 face channels and the four frame ones');
	const link = connectCamera((r) => seen.push(r), core, fake.env);
	const sample = faceSample(1200, 0.5, 0);
	fake.sample(sample);
	assert.equal(seen.length, 1);
	assert.equal(seen[0].sample, sample, 'the sample rides along');
	assert.equal(seen[0].values[FACE_ADDRESSES[0]], 0);
	assert.equal(seen[0].values[CAMERA_VALUE_ORDER[58]], 58, 'every answer lands on its own address');
	assert.equal(seen[0].blink, true, 'the core answers the blink');
	assert.equal(calls[0], `fold 52 ${Math.PI / 4} ${-Math.PI / 8} 0 0 0 0 0`);
	assert.equal(calls[1], 'blink 52 1200');
	link.close();
	assert.equal(fake.handlers.length, 0, 'close stops the tracker');
	fake.sample(faceSample(1300, 0.5, 0));
	assert.equal(seen.length, 1, 'nothing arrives after the close');
});

test('a fixed 55-number face sample gives deck-core’s values through the real wasm, and a closed burst is one blink', { skip }, async () => {
	const wasm = await WasmCore.instantiate(readFileSync(path), 48_000, 2);
	const core = new CameraSensors(wasm);
	const fake = fakeEnv();
	const readings: CameraReading[] = [];
	const link = connectCamera((r) => readings.push(r), core, fake.env);
	assert.equal(FACE_NAMES.length, 52);

	fake.sample(faceSample(1_000, 0.75, 0.6));
	assert.equal(readings.length, 1);
	const values = readings[0].values;
	close(values[FACE_ADDRESSES[FACE_JAW_OPEN]], 0.75, 'face:jawOpen');
	close(values[FACE_YAW], 0.5, 'face:yaw (π/4 rad reads 0.5)');
	close(values[FACE_PITCH], -0.25, 'face:pitch (-π/8 rad)');
	close(values[FACE_ROLL], 0, 'face:roll');
	close(values[FRAME_MOTION], 0, 'frame:motion before any frame analysis');
	assert.equal(readings[0].blink, true, 'both eyes past the threshold is one blink');

	fake.sample(faceSample(1_050, 0.75, 0.6));
	assert.equal(readings[1].blink, false, 'still shut: no second blink');
	fake.sample(faceSample(1_100, 0, 0));
	assert.equal(readings[2].blink, false, 'open again: no blink');
	fake.sample(faceSample(1_150, 0.75, 0.6));
	assert.equal(readings[3].blink, false, `inside deck-core’s ${BLINK_CAP_MS} ms cap: none`);
	fake.sample(faceSample(1_300, 0, 0));
	fake.sample(faceSample(1_310, 0.75, 0.6));
	assert.equal(readings[5].blink, true, 'the cap boundary lets the next one through');
	link.close();
	assert.equal(fake.handlers.length, 0, 'close stops the tracker');

	const frameFake = fakeEnv();
	const frame: CameraReading[] = [];
	const frameLink = connectCamera((r) => frame.push(r), core, frameFake.env);
	frameFake.sample({ ...faceSample(2_000, 0, 0), energy: 0.6, centroid: [0.25, 0.75], luma: 0.4, yaw: 3.0 });
	const f = frame[0].values;
	close(f[FRAME_MOTION], 0.6, 'frame:motion');
	close(f[FRAME_X], 0.25, 'frame:x');
	close(f[FRAME_Y], 0.75, 'frame:y');
	close(f[FRAME_LUMA], 0.4, 'frame:luma');
	close(f[FACE_YAW], 1, 'a head past a right angle reads 1');
	frameLink.close();
});
