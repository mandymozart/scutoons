// phone-motion.test.ts (#1214 U12): the phone page's motion stream on a fake MotionEnv and a fake sink – nothing goes
// before the tap, the first sample after it carries the 10 channels, at most 60 / s, and a denied sensor is one word.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { MotionStatus } from '@scutoons/live';
import { PhoneMotion, PHONE_MOTION_GAP_MS, type PhoneMotionSink } from '../src/phone-motion.ts';
import type { DeviceMotionLike, DeviceOrientationLike, MotionCore, MotionEnv } from '../src/motion.ts';

type Kind = 'devicemotion' | 'deviceorientation';
type Listener = ((e: DeviceMotionLike) => void) | ((e: DeviceOrientationLike) => void);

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
		set now(ms: number) {
			clock = ms;
		},
		motion(e: DeviceMotionLike) {
			(listeners.devicemotion as ((e: DeviceMotionLike) => void) | undefined)?.(e);
		}
	};
}

/** deck-core's rules through the wasm are another unit's; this keeps the adapter's raw sample at identity orientation */
const stillCore = (): MotionCore => ({
	motionOrientation: () => [0, 0, 0, 1],
	motionFold: () => [0, 0, 0, 0],
	motionShake: () => false,
	motionShakeReset: () => {}
});

function fakeSink() {
	const sent: { t: number; status: MotionStatus; v: readonly number[] }[] = [];
	const sink: PhoneMotionSink = { motion: (t, status, v) => sent.push({ t, status, v }) };
	return { sink, sent };
}

test('U12: no sample before the tap; the first one after it is live with the 10 channels', async () => {
	const fake = fakeEnv();
	const { sink, sent } = fakeSink();
	const phone = new PhoneMotion(sink);
	fake.motion({ accelerationIncludingGravity: { x: 1, y: 2, z: 3 }, timeStamp: 5 });
	assert.equal(sent.length, 0, 'nothing goes before the tap');
	assert.deepEqual(fake.calls, [], 'no listener before the tap');

	fake.now = 100;
	const asked: string[] = [];
	const started = await phone.start(stillCore(), {
		env: fake.env,
		supported: true,
		askMotion: async () => {
			asked.push('ask');
			return 'granted';
		}
	});
	assert.equal(started, 'live');
	assert.deepEqual(asked, ['ask'], 'the tap asks the browser’s question');
	assert.equal(phone.state, 'live');
	assert.deepEqual(fake.calls, ['+deviceorientation', '+devicemotion']);

	fake.motion({ accelerationIncludingGravity: { x: 1, y: 2, z: 3 }, rotationRate: { alpha: 0, beta: 0, gamma: 90 }, timeStamp: 5 });
	assert.equal(sent.length, 1);
	assert.equal(sent[0].status, 'live');
	assert.equal(sent[0].t, 100);
	assert.equal(sent[0].v.length, 10, 'accel xyz, rotation xyz, orientation xyzw');
	const D = Math.PI / 180;
	// DeviceMotion's alpha is around z, beta around x, gamma around y; the sample takes x/y/z in rad/s
	assert.deepEqual([...sent[0].v], [1, 2, 3, 0, 90 * D, 0, 0, 0, 0, 1]);

	phone.close();
	fake.motion({ accelerationIncludingGravity: { x: 9, y: 9, z: 9 } });
	assert.equal(sent.length, 1, 'the page closed: the sensor let go');
	assert.deepEqual(fake.calls.slice(-2), ['-deviceorientation', '-devicemotion']);
});

test('U12: at most 60 samples a second; a second sample inside the gap sends nothing', async () => {
	const fake = fakeEnv();
	const { sink, sent } = fakeSink();
	const phone = new PhoneMotion(sink);
	assert.equal(await phone.start(stillCore(), { env: fake.env, supported: true }), 'live');
	const at = (ms: number) => {
		fake.now = ms;
		fake.motion({ accelerationIncludingGravity: { x: 0, y: 0, z: 9.81 } });
	};
	at(0);
	assert.equal(sent.length, 1);
	at(PHONE_MOTION_GAP_MS - 1);
	assert.equal(sent.length, 1, 'inside the gap: dropped');
	at(PHONE_MOTION_GAP_MS);
	assert.equal(sent.length, 2, 'the next allowed sample goes');
	at(PHONE_MOTION_GAP_MS + 1);
	assert.equal(sent.length, 2, 'still inside the gap after it');
	phone.close();
});

test('U12: denied is one word and never a listener; unavailable is asked for nothing', async () => {
	const deniedEnv = fakeEnv();
	const deniedSink = fakeSink();
	let deniedAsked = 0;
	const denied = new PhoneMotion(deniedSink.sink);
	const deniedState = await denied.start(stillCore(), {
		env: deniedEnv.env,
		supported: true,
		askMotion: async () => {
			deniedAsked++;
			return 'denied';
		}
	});
	assert.equal(deniedState, 'denied');
	assert.equal(deniedAsked, 1);
	assert.deepEqual(deniedSink.sent.map((s) => [s.status, s.v.length]), [['denied', 0]]);
	assert.deepEqual(deniedEnv.calls, [], 'denied: no listener');

	const goneEnv = fakeEnv();
	const goneSink = fakeSink();
	let goneAsked = 0;
	const gone = new PhoneMotion(goneSink.sink);
	const goneState = await gone.start(stillCore(), {
		env: goneEnv.env,
		supported: false,
		askMotion: async () => {
			goneAsked++;
			return 'granted';
		}
	});
	assert.equal(goneState, 'unavailable');
	assert.equal(goneAsked, 0, 'an unavailable sensor is not asked for');
	assert.deepEqual(goneSink.sent.map((s) => [s.status, s.v.length]), [['unavailable', 0]]);
	assert.deepEqual(goneEnv.calls, []);
});

test('U12: one start; a close while the answer is pending sends nothing when it lands', async () => {
	const fake = fakeEnv();
	const { sink, sent } = fakeSink();
	const phone = new PhoneMotion(sink);
	let answer: (v: string) => void = () => {};
	const pending = phone.start(stillCore(), { env: fake.env, supported: true, askMotion: () => new Promise<string>((r) => (answer = r)) });
	assert.equal(await phone.start(stillCore(), { env: fake.env, supported: true, askMotion: async () => 'granted' }), 'unneeded', 'one start at a time');
	phone.close();
	answer('granted');
	assert.equal(await pending, 'unneeded', 'closed: no sensor');
	assert.equal(sent.length, 0, 'a closed page sends nothing');
	assert.deepEqual(fake.calls, ['+deviceorientation', '+devicemotion', '-deviceorientation', '-devicemotion'], 'the late grant attached and let go at once');
});
