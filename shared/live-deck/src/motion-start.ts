// motion-start.ts (#1214 U3): the browser motion sensor's Start-tap gate. This adapter asks only when a loaded source
// wants motion, then connects the U2 sensor bridge; the sensor rules themselves run in deck-core through live-core wasm.
import { WasmCore } from '@scutoons/live-core/engine';
import { MotionSensors } from '@scutoons/live-core/motion';
import {
	browserMotionEnv,
	connectMotion,
	motionSupported,
	type AskMotion,
	type MotionCore,
	type MotionEnv,
	type MotionLink,
	type MotionReading
} from './motion.ts';

type PermissionConstructor = { requestPermission?: () => Promise<string> } | undefined;

/** DeviceMotion and DeviceOrientation can each carry iOS' requestPermission. Ask both; one no means no sensor. */
export function browserMotionAsk(scope: unknown = globalThis): AskMotion | undefined {
	const s = scope as { DeviceMotionEvent?: PermissionConstructor; DeviceOrientationEvent?: PermissionConstructor } | undefined;
	const asks: [object, () => Promise<string>][] = [];
	for (const owner of [s?.DeviceMotionEvent, s?.DeviceOrientationEvent]) {
		if (owner && typeof owner.requestPermission === 'function') asks.push([owner, owner.requestPermission]);
	}
	if (!asks.length) return undefined;
	return async () => {
		for (const [owner, ask] of asks) {
			if ((await ask.call(owner)) !== 'granted') return 'denied';
		}
		return 'granted';
	};
}

/** whether loaded mapping/canvas text names a motion source (`motion tilt.x …` in controls text, `motion:…` in a canvas) */
export const motionWanted = (text: string) => /(^|[^a-z0-9_])motion(?:\s|:)/.test(text.toLowerCase());

export type MotionStartState = 'unneeded' | 'unavailable' | 'denied' | 'started';

export interface MotionStart {
	state: MotionStartState;
	link: MotionLink | null;
}

export interface MotionStartOptions {
	env?: MotionEnv;
	/** the permission answer; default the environment's `askMotion` (or the browser's question for its own environment) */
	askMotion?: AskMotion;
	/** the capability answer; tests pass it so no window is touched */
	supported?: boolean;
}

/** A motion core only has to be made after permission was granted (the wasm is not fetched for a denied or unneeded sensor).
 *  A string / URL is the live_core.wasm to fetch then; a function is the lazy maker. */
export type MotionCoreSource = MotionCore | string | URL | (() => Promise<MotionCore>);

/** deck-core's motion rules in their own live_core.wasm instance, fetched lazily at the Start tap. */
export async function motionCoreFromWasm(wasm: string | URL): Promise<MotionSensors> {
	const answer = await fetch(wasm);
	if (!answer.ok) throw new Error(`live_core.wasm: ${answer.status}`);
	const core = await WasmCore.instantiate(await answer.arrayBuffer(), 48_000, 2);
	return new MotionSensors(core);
}

/** Start the browser motion sensor only when a loaded source wants it. Anything but granted leaves the deck playing without a listener. */
export async function startMotionIfWanted(
	wanted: boolean,
	onReading: (reading: MotionReading) => void,
	core: MotionCoreSource,
	options: MotionStartOptions = {}
): Promise<MotionStart> {
	if (!wanted) return { state: 'unneeded', link: null };
	if (!(options.supported ?? motionSupported())) return { state: 'unavailable', link: null };
	const env = options.env ?? browserMotionEnv();
	const ask = options.askMotion ?? env.askMotion ?? (options.env ? undefined : browserMotionAsk());
	try {
		if (ask && (await ask()) !== 'granted') return { state: 'denied', link: null };
	} catch {
		return { state: 'denied', link: null };
	}
	try {
		const motionCore = typeof core === 'function' ? await core() : typeof core === 'string' || core instanceof URL ? await motionCoreFromWasm(core) : core;
		return { state: 'started', link: connectMotion(onReading, motionCore, env) };
	} catch {
		return { state: 'unavailable', link: null };
	}
}

/** The sensor's lifecycle behind the deck's Start tap (#1214 U3/U5): one start at a time, a close with the deck – even
 *  while the permission answer or the wasm fetch is still pending – no retry once started, readings buffered for the frame. */
export class MotionGate {
	private link: MotionLink | null = null;
	private starting = false;
	private closed = false;
	private readings: MotionReading[] = [];

	/** the readings nobody else took since the last frame */
	takeReadings(): MotionReading[] { return this.readings.splice(0); }

	/** the deck's Start tap: ask only when the loaded text names a motion source → the state the panel names */
	async start(text: string | undefined, core: MotionCoreSource, onReading?: (reading: MotionReading) => void, options: MotionStartOptions = {}): Promise<MotionStartState> {
		if (this.link || this.starting || this.closed) return 'unneeded';
		this.starting = true;
		try {
			const started = await startMotionIfWanted(!!text && motionWanted(text), onReading ?? ((reading: MotionReading) => void this.readings.push(reading)), core, options);
			if (started.state === 'started') {
				if (this.closed) started.link?.close();
				else this.link = started.link;
			}
			return started.state;
		} finally {
			this.starting = false;
		}
	}

	close() {
		this.closed = true;
		this.link?.close();
		this.link = null;
		this.readings.length = 0;
	}
}
