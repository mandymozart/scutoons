// motion.test.ts (#1214 U2): the browser motion bridge on a fake MotionEnv – a phone held at 30°, a turn and a
// shake burst produce deck-core U1's values through the real live_core.wasm; no browser window or real sensor is touched.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { WasmCore } from '../../live-core/src/engine.ts';
import { MotionSensors } from '../../live-core/src/motion.ts';
import { wasmPath } from '../../live-core/scripts/wasm.ts';
import { Hands } from '../src/controls.ts';
import { MotionGate, browserMotionAsk, motionWanted, startMotionIfWanted } from '../src/motion-start.ts';
import { controlsOf } from './controls-core.ts';
import {
	connectMotion,
	motionSupported,
	MOTION_ACCEL,
	MOTION_TILT_X,
	MOTION_TILT_Y,
	MOTION_TURN,
	type DeviceMotionLike,
	type DeviceOrientationLike,
	type MotionCore,
	type MotionEnv,
	type MotionReading
} from '../src/motion.ts';

type Kind = 'devicemotion' | 'deviceorientation';
type Listener = ((e: DeviceMotionLike) => void) | ((e: DeviceOrientationLike) => void);

const path = wasmPath();
const skip = existsSync(path) ? false : 'live_core.wasm is not built – npm run build:wasm -w shared/live-core';

function fakeEnv() {
	const listeners: Partial<Record<Kind, Listener>> = {};
	const calls: string[] = [];
	let clock = 0;
	const env = {
		addEventListener(type: Kind, fn: Listener) {
			calls.push(`+${type}`);
			listeners[type] = fn;
		},
		removeEventListener(type: Kind, fn: Listener) {
			calls.push(`-${type}`);
			if (listeners[type] === fn) delete listeners[type];
		},
		now: () => clock,
		screenAngle: () => 0
	} as MotionEnv;
	return {
		env,
		calls,
		listeners,
		set now(ms: number) {
			clock = ms;
		},
		motion(e: DeviceMotionLike) {
			(listeners.devicemotion as ((e: DeviceMotionLike) => void) | undefined)?.(e);
		},
		orientation(e: DeviceOrientationLike) {
			(listeners.deviceorientation as ((e: DeviceOrientationLike) => void) | undefined)?.(e);
		}
	};
}

const close = (a: number, b: number, label: string) => assert.ok(Math.abs(a - b) < 1e-6, `${label}: ${a} != ${b}`);

test('motion support is a capability the caller passes in, never a window lookup in the test', () => {
	assert.equal(motionSupported({ DeviceMotionEvent: function DeviceMotionEvent() {} }), true);
	assert.equal(motionSupported({}), false);
});

test('U3: the browser permission question asks both motion APIs and one no is denied', async () => {
	const calls: string[] = [];
	const api = (name: string, answer: string) => ({
		async requestPermission() {
			calls.push(name);
			return answer;
		}
	});
	const ask = browserMotionAsk({ DeviceMotionEvent: api('motion', 'granted'), DeviceOrientationEvent: api('orientation', 'denied') });
	assert.equal(await ask?.(), 'denied');
	assert.deepEqual(calls, ['motion', 'orientation']);
	assert.equal(browserMotionAsk({}), undefined, 'a browser without the question needs no prompt answer');
});

const stillCore = (): MotionCore => ({
	motionOrientation: () => [0, 0, 0, 1],
	motionFold: () => [0, 0, 0, 0],
	motionShake: () => false,
	motionShakeReset: () => {}
});

test('U3: the Start tap asks only when a motion source is wanted; denied never listens, granted starts', async () => {
	assert.equal(motionWanted('motion tilt.x voice.cutoff\n'), true, 'the controls text source line');
	assert.equal(motionWanted('source = "motion:tilt.x"'), true, 'a canvas source address');
	assert.equal(motionWanted('cc 1 7 voice.cutoff\n'), false);
	assert.equal(motionWanted('emotion tilt.x voice.cutoff\n'), false);

	let asked = 0;
	const askMotion = async () => {
		asked++;
		return 'granted';
	};
	const unneeded = fakeEnv();
	unneeded.env.askMotion = askMotion;
	const skipped = await startMotionIfWanted(false, () => {}, stillCore(), { env: unneeded.env, supported: true });
	assert.equal(skipped.state, 'unneeded');
	assert.equal(asked, 0, 'no source: no prompt');
	assert.deepEqual(unneeded.calls, []);

	const deniedEnv = fakeEnv();
	deniedEnv.env.askMotion = async () => 'denied';
	const denied = await startMotionIfWanted(true, () => {}, stillCore(), { env: deniedEnv.env, supported: true });
	assert.equal(denied.state, 'denied');
	assert.equal(denied.link, null);
	assert.deepEqual(deniedEnv.calls, [], 'denied: no listener');

	const unavailableEnv = fakeEnv();
	let unavailableAsked = 0;
	unavailableEnv.env.askMotion = async () => {
		unavailableAsked++;
		return 'granted';
	};
	const unavailable = await startMotionIfWanted(true, () => {}, stillCore(), {
		env: unavailableEnv.env,
		supported: false
	});
	assert.equal(unavailable.state, 'unavailable');
	assert.equal(unavailableAsked, 0, 'an unavailable sensor is not asked for');
	assert.deepEqual(unavailableEnv.calls, []);

	const grantedEnv = fakeEnv();
	grantedEnv.env.askMotion = askMotion;
	const granted = await startMotionIfWanted(true, () => {}, stillCore(), { env: grantedEnv.env, supported: true });
	assert.equal(granted.state, 'started');
	assert.equal(asked, 1);
	assert.deepEqual(grantedEnv.calls, ['+deviceorientation', '+devicemotion']);
	granted.link?.close();
});

test('U3: the gate starts once at the tap, and a close with the deck closes even a pending start', async () => {
	const fake = fakeEnv();
	let answer: (v: string) => void = () => {};
	fake.env.askMotion = () => new Promise<string>((resolve) => (answer = resolve));
	const gate = new MotionGate();
	const text = 'motion tilt.x voice.cutoff';
	assert.equal(await gate.start('cc 1 7 voice.cutoff', stillCore(), () => {}, { env: fake.env, supported: true }), 'unneeded', 'no motion source: nothing starts');
	const pending = gate.start(text, stillCore(), () => {}, { env: fake.env, supported: true });
	assert.equal(await gate.start(text, stillCore(), () => {}, { env: fake.env, supported: true }), 'unneeded', 'one start at a time');
	gate.close();
	answer('granted');
	assert.equal(await pending, 'started');
	assert.deepEqual(fake.calls.filter((c) => c.startsWith('-')), ['-deviceorientation', '-devicemotion'], 'the pending start closes with the deck');
	assert.equal(await gate.start(text, stillCore(), () => {}, { env: fake.env, supported: true }), 'unneeded', 'a closed gate does not start again');
});

test('U5: the frame tick feeds every buffered reading to the controls', async () => {
	const fake = fakeEnv();
	const gate = new MotionGate();
	const view = controlsOf();
	const hands = new Hands(view, { value: {}, touch: 0, setParam() {} }, {});
	assert.equal(await gate.start('motion tilt.x voice.cutoff', stillCore(), undefined, { env: fake.env, supported: true }), 'started');
	fake.motion({ accelerationIncludingGravity: { x: 0, y: 0, z: 9.81 }, timeStamp: 10 });
	fake.motion({ accelerationIncludingGravity: { x: 0, y: 0, z: 9.82 }, timeStamp: 20 });
	assert.equal(view.calls.filter((call) => call[0] === 'motion').length, 0, 'nothing before the frame');
	for (const reading of gate.takeReadings()) hands.motion(reading.sample);
	assert.equal(view.calls.filter((call) => call[0] === 'motion').length, 2, 'the stub view records every sample');
	assert.equal(gate.takeReadings().length, 0, 'taken once');
	gate.close();
});

test('a fake env at 30° produces U1’s motion values from deck-core wasm, and a spike burst is one rate-capped shake', { skip }, async () => {
	const wasm = await WasmCore.instantiate(readFileSync(path), 48_000, 2);
	const core = new MotionSensors(wasm);
	const fake = fakeEnv();
	const readings: MotionReading[] = [];
	const link = connectMotion((r) => readings.push(r), core, fake.env);
	assert.deepEqual(fake.calls, ['+deviceorientation', '+devicemotion']);

	fake.orientation({ alpha: 0, beta: 0, gamma: 30 });
	assert.equal(readings.length, 0, 'orientation carries the sample orientation but is not a motion reading alone');
	fake.motion({
		accelerationIncludingGravity: { x: 4.905, y: -2.4525, z: 9.81 },
		rotationRate: { alpha: 171.88733853924697, beta: 0, gamma: 0 },
		timeStamp: 1000
	});
	assert.equal(readings.length, 1);
	const first = readings[0];
	close(first.values[MOTION_TILT_X], 0.5, 'motion:tilt.x');
	close(first.values[MOTION_TILT_Y], -0.25, 'motion:tilt.y');
	close(first.values[MOTION_TURN], 3 / (Math.PI * 2), 'motion:turn');
	close(first.values[MOTION_ACCEL], 0.07143834459395988, 'motion:accel');
	close(first.sample.rotation[2], 3, 'rotation rate is degrees/s at the browser, rad/s in the sample');
	assert.notDeepEqual(first.sample.orientation, [0, 0, 0, 1], 'the 30° orientation rode along');
	assert.equal(first.shake, false);

	const spike = (timeStamp: number) =>
		fake.motion({
			accelerationIncludingGravity: { x: 0, y: 0, z: 9.81 + 9 },
			rotationRate: { alpha: 0, beta: 0, gamma: 0 },
			timeStamp
		});
	spike(1100);
	spike(1200);
	spike(1600);
	assert.deepEqual(readings.slice(1).map((r) => r.shake), [true, false, true], 'one shake, none inside the cap, one at its boundary');
	assert.equal(readings[1].sample.atMs, 1100);

	link.close();
	assert.deepEqual(fake.calls.at(-2), '-deviceorientation');
	assert.deepEqual(fake.calls.at(-1), '-devicemotion');
	fake.motion({ accelerationIncludingGravity: { x: 0, y: 0, z: 9.81 }, timeStamp: 1700 });
	assert.equal(readings.length, 4, 'the sensor let go');
});
