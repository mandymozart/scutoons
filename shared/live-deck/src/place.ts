// place.ts (#1214): the browser deck's position source. Geolocation is asked at the Start tap and only when the loaded
// text names `place:`; the coarse / precise fold is deck-core's (sensors.rs `fold_place`) through live_core.wasm.
import { motionCoreFromWasm, type MotionStartState } from './motion-start.ts';
import type { MotionCore } from './motion.ts';

/** deck-core's place fold through live_core.wasm: lat, lon, accuracy */
export interface PlaceCore {
	placeFold(lat: number, lon: number, accuracy: number, precise: boolean): [number, number, number];
}

/** the folded values behind `place:lat`, `place:lon` and `place:accuracy` */
export interface PlaceValues {
	lat: number;
	lon: number;
	accuracy: number;
}

/** the parts of a GeolocationPosition / GeolocationPositionError this adapter reads (a test hands in literals) */
export interface PositionLike {
	coords: { latitude: number; longitude: number; accuracy: number };
}
export interface PositionErrorLike {
	code: number;
	PERMISSION_DENIED?: number;
}

/** the parts of navigator.geolocation the adapter uses */
export interface GeolocationLike {
	watchPosition(ok: (p: PositionLike) => void, fail: (e: PositionErrorLike) => void, options?: { enableHighAccuracy?: boolean }): number;
	clearWatch(id: number): void;
}

/** a lazy core shared by the sensors of one Start tap: a wasm URL is fetched once, after the first grant */
export type SensorCoreSource = string | URL | (() => Promise<MotionCore & PlaceCore>);

export function sensorCore(source: SensorCoreSource): () => Promise<MotionCore & PlaceCore> {
	if (typeof source === 'function') return source;
	let made: Promise<MotionCore & PlaceCore> | null = null;
	return () => (made ??= motionCoreFromWasm(source));
}

/** what loaded text asks of the position: nothing, a `place:` source (coarse), or `position.precise` declared too */
export function placeWanted(text: string | undefined): '' | 'coarse' | 'precise' {
	const t = (text ?? '').toLowerCase();
	if (!/(^|[^a-z0-9_])place:/.test(t)) return '';
	return t.includes('position.precise') ? 'precise' : 'coarse';
}

export const browserGeolocation = (scope: unknown = globalThis): GeolocationLike | undefined =>
	(scope as { navigator?: { geolocation?: GeolocationLike } } | undefined)?.navigator?.geolocation;

/** The position source behind the Start tap: the first answer is the state the panel names, every later fix replaces
 *  `latest`; a close with the deck clears the watch, even while the first answer is pending. One ask per deck. */
export class PlaceGate {
	/** the latest folded fix (null before the first one) */
	latest: PlaceValues | null = null;
	private geo: GeolocationLike | undefined;
	private watch: number | null = null;
	private asked = false;
	private closed = false;

	async start(text: string | undefined, core: SensorCoreSource, geo: GeolocationLike | undefined = browserGeolocation()): Promise<MotionStartState> {
		const want = placeWanted(text);
		if (this.asked || this.closed || !want) return 'unneeded';
		if (!geo) return 'unavailable';
		this.asked = true;
		this.geo = geo;
		const lazy = sensorCore(core);
		let first: (state: MotionStartState) => void = () => {};
		const answered = new Promise<MotionStartState>((r) => (first = r));
		this.watch = geo.watchPosition(
			async (p) => {
				try {
					const c = await lazy();
					if (this.closed) return first('unneeded');
					const [lat, lon, accuracy] = c.placeFold(p.coords.latitude, p.coords.longitude, p.coords.accuracy, want === 'precise');
					this.latest = { lat, lon, accuracy };
					first('started');
				} catch {
					if (!this.latest) this.close();
					first('unavailable');
				}
			},
			(e) => {
				if (this.latest) return;
				this.close();
				first(e.code === (e.PERMISSION_DENIED ?? 1) ? 'denied' : 'unavailable');
			},
			{ enableHighAccuracy: want === 'precise' }
		);
		return answered;
	}

	close() {
		this.closed = true;
		if (this.watch !== null) this.geo?.clearWatch(this.watch);
		this.watch = null;
		this.latest = null;
	}
}
