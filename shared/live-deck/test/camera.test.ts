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
import { browserCameraEnv, cameraWanted, CameraGate, startCameraIfWanted, type CameraMediaEnv, type CameraStream } from '../src/camera-start.ts';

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

// #1215 U3: the Start-tap gate and the on-demand start. Every browser answer is the test's; no permission prompt, camera
// or window is touched, and the wasm only counts as fetched when the stub below says so.

/** a fake camera core: each answer is the contract's index, so an assertion can name the channel it landed on */
function indexCore(): CameraCore {
	return { cameraFold: () => CAMERA_VALUE_ORDER.map((_, i) => i), cameraBlink: () => false };
}

/** a fake camera question: it logs the ask, answers what the test says and hands back a stream whose stop is logged */
function fakeMedia(reply: () => Promise<CameraStream>, log: string[] = []) {
	const stream: CameraStream = { stop: () => void log.push('stop') };
	const env: CameraMediaEnv = {
		getUserMedia: async () => {
			log.push('ask');
			return reply();
		}
	};
	return { env, stream };
}

test('U3: only a loaded text that names a camera source wants the camera', () => {
	assert.equal(cameraWanted('face:jawOpen voice.cutoff\n'), true, 'the face: scope');
	assert.equal(cameraWanted('frame:motion sway.rate\n'), true, 'the frame: scope');
	assert.equal(cameraWanted('camera jaw.open voice.cutoff\n'), true, 'U6’s `camera <name>` controls line');
	assert.equal(cameraWanted('camera:focus voice.cutoff\n'), false, 'camera: is the scene camera’s place (A14)');
	assert.equal(cameraWanted('surface:jawOpen voice.cutoff\n'), false, 'a longer word is no scope');
	assert.equal(cameraWanted('cc 1 7 voice.cutoff\n'), false);
	assert.equal(cameraWanted(''), false);
});

test('U3: nothing asks for a camera the text does not name or the browser lacks, and a denial makes no core', async () => {
	let made = 0;
	const core = () => {
		made++;
		return Promise.resolve(indexCore());
	};
	const log: string[] = [];
	const media = fakeMedia(async () => media.stream, log);
	assert.equal((await startCameraIfWanted(false, () => {}, core, { env: media.env, supported: true })).state, 'unneeded');
	assert.equal((await startCameraIfWanted(true, () => {}, core, { env: media.env, supported: false })).state, 'unavailable');
	assert.deepEqual(log, [], 'unneeded and unavailable never ask');
	assert.equal(made, 0, 'and never make the core');
	let asked = 0;
	const deniedMedia: CameraMediaEnv = {
		getUserMedia: async () => {
			asked++;
			throw Object.assign(new Error('no'), { name: 'NotAllowedError' });
		}
	};
	const denied = await startCameraIfWanted(true, () => {}, core, { env: deniedMedia, supported: true });
	assert.equal(denied.state, 'denied', 'one line, the deck plays on');
	assert.equal(denied.stream, null);
	assert.equal(asked, 1);
	assert.equal(made, 0, 'a denied camera never fetches the wasm');
});

test('U3: the wasm is fetched only after the grant – never for a text that names nothing, never for a denial', { skip }, async () => {
	const real = globalThis.fetch;
	let fetched = 0;
	const granted: string[] = [];
	globalThis.fetch = (async () => {
		fetched++;
		granted.push('fetch');
		return { ok: true, arrayBuffer: async () => readFileSync(path) };
	}) as unknown as typeof fetch;
	try {
		const noStream: CameraStream = { stop: () => {} };
		assert.equal((await startCameraIfWanted(false, () => {}, path, { env: { getUserMedia: async () => noStream }, supported: true })).state, 'unneeded');
		const refused = await startCameraIfWanted(true, () => {}, path, {
			env: {
				getUserMedia: async () => {
					throw Object.assign(new Error('no'), { name: 'NotAllowedError' });
				}
			},
			supported: true
		});
		assert.equal(refused.state, 'denied');
		assert.equal(fetched, 0, 'no grant: no wasm fetched');
		assert.equal(granted.length, 0, 'nothing is fetched before the grant');

		const started = await startCameraIfWanted(true, () => {}, path, {
			env: {
				getUserMedia: async () => {
					granted.push('ask');
					return { stop: () => void granted.push('stop') };
				}
			},
			supported: true
		});
		assert.equal(started.state, 'started');
		assert.equal(fetched, 1, 'the one fetch after the grant');
		assert.deepEqual(granted, ['ask', 'fetch'], 'the permission answer comes before the wasm');
		started.stream?.stop();
		assert.deepEqual(granted, ['ask', 'fetch', 'stop'], 'the gate stops the stream it opened');
	} finally {
		globalThis.fetch = real;
	}
});

test('U3: the gate starts once at the tap and a close with the deck stops a pending stream', async () => {
	const log: string[] = [];
	let answer: ((stream: CameraStream) => void) | null = null;
	const env: CameraMediaEnv = {
		getUserMedia: () => {
			log.push('ask');
			return new Promise<CameraStream>((resolve) => (answer = resolve));
		}
	};
	const stream: CameraStream = { stop: () => void log.push('stop') };
	const gate = new CameraGate();
	const text = 'face:jawOpen voice.cutoff';
	assert.equal(await gate.start('cc 1 7 voice.cutoff', indexCore(), () => {}, { env, supported: true }), 'unneeded', 'no camera source: nothing asked');
	assert.deepEqual(log, [], 'nothing asked for a text that names no camera');
	const pending = gate.start(text, indexCore(), () => {}, { env, supported: true });
	assert.equal(await gate.start(text, indexCore(), () => {}, { env, supported: true }), 'unneeded', 'one start at a time');
	gate.close();
	answer!(stream);
	assert.equal(await pending, 'started');
	assert.deepEqual(log, ['ask', 'stop'], 'the stream is stopped when the pending start lands after the close');
	assert.equal(await gate.start(text, indexCore(), () => {}, { env, supported: true }), 'unneeded', 'a closed gate does not start again');
});

test('U3: a tracker’s sample reaches the gate’s buffer while open, and a close lets the tracker go', async () => {
	let handler: ((sample: CameraSample) => void) | null = null;
	let trackerClosed = 0;
	const gate = new CameraGate();
	const state = await gate.start('frame:luma voice.cutoff', indexCore(), undefined, {
		env: { getUserMedia: async () => ({ stop: () => {} }) },
		supported: true,
		tracker: () => ({
			onSample(h) {
				handler = h;
				return () => void trackerClosed++;
			}
		})
	});
	assert.equal(state, 'started');
	handler!(faceSample(1_000, 0.5, 0));
	const [reading] = gate.takeReadings();
	assert.equal(reading.values[FACE_ADDRESSES[FACE_JAW_OPEN]], FACE_JAW_OPEN, 'the contract’s index: face:jawOpen is 25');
	assert.equal(reading.blink, false, 'the core answers the blink');
	assert.equal(gate.takeReadings().length, 0, 'taken once');
	gate.close();
	assert.equal(trackerClosed, 1, 'the tracker is closed with the deck');
});

test('U3: the browser’s camera env is the caller’s scope, never a window lookup in the test', async () => {
	assert.equal(browserCameraEnv({}), undefined);
	assert.equal(browserCameraEnv({ navigator: { mediaDevices: {} } }), undefined);
	const stops = { left: 0, right: 0 };
	const tracks = [
		{ stop: () => void stops.left++ },
		{ stop: () => void stops.right++ }
	];
	const env = browserCameraEnv({ navigator: { mediaDevices: { getUserMedia: async () => ({ getTracks: () => tracks }) } } });
	assert.ok(env);
	const stream = await env.getUserMedia({ video: true, audio: false });
	stream.stop();
	assert.deepEqual(stops, { left: 1, right: 1 }, 'every track is stopped');
});
