// camera-start.ts (#1215 U3): the browser camera source's Start-tap gate. It asks getUserMedia only when the loaded
// mapping or canvas text names a camera source, fetches live_core.wasm only after the grant, and hands the tracker's
// samples (U4's worker) to deck-core's fold and blink through camera-input.ts. No frame and no `window` is read here:
// the capability and the media question are the caller's, so a test answers both.
import { CameraSensors } from '@scutoons/live-core/camera';
import { WasmCore } from '@scutoons/live-core/engine';
import { cameraSupported, connectCamera, type CameraCore, type CameraEnv, type CameraInputLink, type CameraReading } from './camera-input.ts';
import type { MotionStartState } from './motion-start.ts';

/** the four answers the panel names – the same words as the other sensors' gates */
export type CameraStartState = MotionStartState;

/** an opened camera: the gate owns its stop (the tracks' end); the tracker reads the platform stream */
export interface CameraStream {
	stop(): void;
	/** the platform's own stream (the tracker's frames come from it); absent in a test's literal */
	media?: unknown;
}

/** the browser's camera question (a test hands in its own, never `window`) */
export interface CameraMediaEnv {
	getUserMedia(constraints: { video: boolean; audio: boolean }): Promise<CameraStream>;
}

/** navigator.mediaDevices.getUserMedia behind a stream whose `stop` ends every track; undefined where there is no camera */
export function browserCameraEnv(scope: unknown = globalThis): CameraMediaEnv | undefined {
	type Media = { getUserMedia?: (c: { video: boolean; audio: boolean }) => Promise<{ getTracks(): { stop(): void }[] }> };
	const media = (scope as { navigator?: { mediaDevices?: Media } } | undefined)?.navigator?.mediaDevices;
	if (typeof media?.getUserMedia !== 'function') return undefined;
	const get = media.getUserMedia.bind(media);
	return {
		async getUserMedia(constraints) {
			const stream = await get(constraints);
			return { stop: () => { for (const track of stream.getTracks()) track.stop(); }, media: stream };
		}
	};
}

/** whether loaded text names a camera source: a `face:` or `frame:` address (U1's words) or U6's `camera <name>` controls
 *  line – never `camera:`, which is the scene camera's place (A14). The shape of motion-start.ts' `motionWanted`. */
export const cameraWanted = (text: string) => /(^|[^a-z0-9_])(?:face:|frame:|camera\s)/.test(text.toLowerCase());

/** the browser says a denial by name: only NotAllowedError is the person's no, everything else is a missing camera */
const denied = (e: unknown) => (e as { name?: string } | undefined)?.name === 'NotAllowedError';

export interface CameraStart {
	state: CameraStartState;
	link: CameraInputLink | null;
	stream: CameraStream | null;
}

/** where the frames' samples come from once the stream is open: U4's worker (absent: the gate opens the stream only) */
export type CameraTracker = (stream: CameraStream) => CameraEnv;

export interface CameraStartOptions {
	env?: CameraMediaEnv;
	/** the tracker that turns frames into samples; the gate folds whatever it hands over through deck-core */
	tracker?: CameraTracker;
	/** the capability answer; tests pass it so no window is touched */
	supported?: boolean;
}

/** a camera core only has to be made after permission was granted (the wasm is not fetched for a denied or unneeded
 *  source). A string / URL is the live_core.wasm to fetch then; a function is the lazy maker. */
export type CameraCoreSource = CameraCore | string | URL | (() => Promise<CameraCore>);

/** deck-core's camera rules in their own live_core.wasm instance, fetched lazily at the Start tap */
export async function cameraCoreFromWasm(wasm: string | URL): Promise<CameraSensors> {
	const answer = await fetch(wasm);
	if (!answer.ok) throw new Error(`live_core.wasm: ${answer.status}`);
	return new CameraSensors(await WasmCore.instantiate(await answer.arrayBuffer(), 48_000, 2));
}

/** Start the camera only when a loaded source wants it: nothing is asked otherwise, and the wasm is fetched only after
 *  the grant. Anything but started leaves the deck playing without a camera – denied and unavailable are one line each. */
export async function startCameraIfWanted(
	wanted: boolean,
	onReading: (reading: CameraReading) => void,
	core: CameraCoreSource,
	options: CameraStartOptions = {}
): Promise<CameraStart> {
	if (!wanted) return { state: 'unneeded', link: null, stream: null };
	if (!(options.supported ?? cameraSupported())) return { state: 'unavailable', link: null, stream: null };
	const env = options.env ?? browserCameraEnv();
	if (!env) return { state: 'unavailable', link: null, stream: null };
	let stream: CameraStream;
	try {
		stream = await env.getUserMedia({ video: true, audio: false });
	} catch (e) {
		return { state: denied(e) ? 'denied' : 'unavailable', link: null, stream: null };
	}
	try {
		const cameraCore = typeof core === 'function' ? await core() : typeof core === 'string' || core instanceof URL ? await cameraCoreFromWasm(core) : core;
		return { state: 'started', link: options.tracker ? connectCamera(onReading, cameraCore, options.tracker(stream)) : null, stream };
	} catch {
		stream.stop();
		return { state: 'unavailable', link: null, stream: null };
	}
}

/** The camera's lifecycle behind the deck's Start tap (#1215 U3): one start at a time, a close with the deck – even while
 *  the permission answer or the wasm fetch is still pending – the stream stopped and the tracker closed, readings buffered
 *  for the frame tick (U6). */
export class CameraGate {
	private link: CameraInputLink | null = null;
	private stream: CameraStream | null = null;
	private starting = false;
	private started = false;
	private closed = false;
	private readings: CameraReading[] = [];

	/** the readings nobody else took since the last frame */
	takeReadings(): CameraReading[] { return this.readings.splice(0); }

	/** the deck's Start tap: ask only when the loaded text names a camera source → the state the panel names */
	async start(text: string | undefined, core: CameraCoreSource, onReading?: (reading: CameraReading) => void, options: CameraStartOptions = {}): Promise<CameraStartState> {
		if (this.started || this.starting || this.closed) return 'unneeded';
		this.starting = true;
		try {
			const answer = await startCameraIfWanted(!!text && cameraWanted(text), onReading ?? ((reading: CameraReading) => void this.readings.push(reading)), core, options);
			if (answer.state === 'started') {
				this.started = true;
				if (this.closed) { answer.link?.close(); answer.stream?.stop(); }
				else { this.link = answer.link; this.stream = answer.stream; }
			}
			return answer.state;
		} finally {
			this.starting = false;
		}
	}

	close() {
		this.closed = true;
		this.link?.close();
		this.link = null;
		this.stream?.stop();
		this.stream = null;
		this.readings.length = 0;
	}
}
