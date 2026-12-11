// phone-motion.ts (#1214 U12): the phone page's motion on the live road. A tap starts the browser's motion sensor and
// the adapter's raw sample – acceleration with gravity, rotation rate, orientation quaternion, the 10 channels of
// deck-module's `Sensor::Motion` – goes to the relay at most 60 / s, its `hand.motion` rate. The core's fold and shake
// stay on the deck (U1); this hands over the sample only. Denied and unavailable are one word each, never a sample.
import type { MotionStatus } from '@scutoons/live';
import {
	browserMotionEnv,
	connectMotion,
	motionSupported,
	type MotionCore,
	type MotionEnv,
	type MotionLink,
	type MotionReading
} from './motion.ts';
import { browserMotionAsk, motionCoreFromWasm, type MotionCoreSource, type MotionStartOptions } from './motion-start.ts';
import type { HandLink } from './hand.ts';

/** the relay's `hand.motion` rate (deck/relay/src/session.rs `MOTION_RATE`, #1214) */
export const PHONE_MOTION_HZ = 60;
/** the smallest gap between two samples the phone sends (ms) */
export const PHONE_MOTION_GAP_MS = 1000 / PHONE_MOTION_HZ;

/** where the phone page's samples go (a hand link's `motion` on the live road) */
export interface PhoneMotionSink {
	/** `t`: the phone's clock (ms); `v`: 10 channels while live, none for a state */
	motion(t: number, status: MotionStatus, v: readonly number[]): void;
}

/** the 10 channels in the wire's order: acceleration x y z (m/s², gravity included), rotation rate x y z (rad/s),
 *  orientation quaternion x y z w */
export const phoneMotionChannels = (reading: MotionReading): number[] => [...reading.sample.accel, ...reading.sample.rotation, ...reading.sample.orientation];

/** #1214: one sample on a hand link's relay client (relay-web's `hand_motion`); false: the link is not joined */
export function sendPhoneMotion(link: HandLink, t: number, status: MotionStatus, v: readonly number[]): boolean {
	const s = link.s;
	s?.core.hand_motion(t, status, Float64Array.from(v));
	s?.run();
	return !!s;
}

/** The phone page's motion stream behind its Start tap: one start, a close with the page, at most 60 samples a second
 *  and nothing before the tap. */
export class PhoneMotion {
	/** the state the page names ('unneeded' before the tap) */
	state: MotionStatus | 'unneeded' = 'unneeded';
	private link: MotionLink | null = null;
	private starting = false;
	private closed = false;
	/** the last sample's time on the sensor's clock (ms) */
	private last = -Infinity;

	constructor(private readonly sink: PhoneMotionSink) {}

	/** The Start tap: ask where the browser asks (iOS), start the sensor, then let the first reading go. The wasm is
	 *  fetched only after a grant; a denied or unavailable sensor costs nothing and sends its one word. */
	async start(core: MotionCoreSource, options: MotionStartOptions = {}): Promise<MotionStatus | 'unneeded'> {
		if (this.starting || this.closed || this.link) return 'unneeded';
		this.starting = true;
		const env = options.env ?? browserMotionEnv();
		try {
			if (!(options.supported ?? motionSupported())) return this.say(env, 'unavailable');
			const ask = options.askMotion ?? env.askMotion ?? (options.env ? undefined : browserMotionAsk());
			try {
				if (ask && (await ask()) !== 'granted') return this.say(env, 'denied');
			} catch {
				return this.say(env, 'denied');
			}
			let motion: MotionCore;
			try {
				motion = typeof core === 'function' ? await core() : typeof core === 'string' || core instanceof URL ? await motionCoreFromWasm(core) : core;
			} catch {
				return this.say(env, 'unavailable');
			}
			const link = connectMotion((reading) => {
				const t = env.now();
				if (t - this.last < PHONE_MOTION_GAP_MS) return;
				this.last = t;
				this.sink.motion(t, 'live', phoneMotionChannels(reading));
			}, motion, env);
			if (this.closed) {
				link.close();
				return 'unneeded';
			}
			this.link = link;
			this.state = 'live';
			return 'live';
		} finally {
			this.starting = false;
		}
	}

	/** one word, no channels; the page names it */
	private say(env: MotionEnv, status: MotionStatus): MotionStatus {
		this.state = status;
		this.sink.motion(env.now(), status, []);
		return status;
	}

	/** the page closed: no listener, no sample after it */
	close(): void {
		this.closed = true;
		this.link?.close();
		this.link = null;
	}
}
