// A reader's phone on a live session's cameras (research/LIVE-CAMERAS.md §3, §5, §5a): the core's link (@scutoons/live-deck
// CameraLink: the hold, the list, the flash, the claim taken again after a drop) and the one handheld (its motion as the
// pose stream). The page shows what they say; here only what the browser keeps (live-cameras.ts) and the page's state.
import type { LiveCamera } from '@scutoons/live';
import { getSessionToken } from '@scutoons/api';
import { CameraLink, loadRelay, type HandLink, type Holding } from '@scutoons/live-deck/hand';
import { API_URL } from './config.ts';
import { Handheld, type HandMode } from '@scutoons/content/storyboard';
import { WASM_BASE } from './live-deck.ts';
import { cameraKey, heldBefore, keepHeld, store } from './live-cameras.ts';

export class CameraSession {
	/** joining · connected · offline · refused (the core's status) */
	status = $state('joining');
	holding = $state<Holding>({ hold: 'none' });
	cameras = $state<LiveCamera[]>([]);
	/** the conductor's flash for the camera it holds */
	flash = $state<Record<string, unknown> | null>(null);
	mode = $state<HandMode>('none');
	tracking = $state(true);
	xr = $state(false);
	denied = $state(false);
	/** #1251: the sensor gave nothing a second after the start (a browser that blocks it, as Brave's Shields do) */
	silent = $state(false);
	/** the phone asked the editor to record its take (Record / Stop; the editor records and keeps it) */
	recording = $state(false);

	private client = '';
	private readonly link: CameraLink;
	readonly hand: Handheld;
	/** #1214: the handheld's link under the camera link (the page's motion samples go on it) */
	readonly relay: HandLink;

	/** `relay` the session's URL; `camera` the page's camera (none: the list); `signedIn` whether the reader is (their
	 *  account facts go in the phone's proof, which a camera's rule may ask) */
	constructor(relay: string, camera?: string, signedIn = false) {
		const s = store();
		this.link = new CameraLink({
			relay,
			key: cameraKey(s),
			api: API_URL,
			user: signedIn ? { bearer: getSessionToken() } : undefined,
			core: loadRelay(WASM_BASE),
			onStatus: (st) => {
				this.status = st.state;
				if (st.client) this.client = st.client;
				this.keep();
			},
			onHolding: (h) => {
				if (h.hold !== 'held') this.recording = false;
				this.holding = h;
				this.keep();
			},
			onCameras: (c) => (this.cameras = c),
			onFlash: (_, settings) => (this.flash = settings)
		});
		this.relay = this.link.link;
		this.hand = new Handheld(this.link.link, () => ([this.mode, this.tracking, this.xr, this.denied, this.silent] = [this.hand.mode, this.hand.tracking, this.hand.xr, this.hand.error === 'denied', this.hand.error === 'silent']));
		this.hand.probe();
		const was = camera ? heldBefore(s, camera) : null;
		if (camera && was) this.link.resume(camera, was);
	}

	/** what this browser holds now, for a reload: kept while joined, once the client id is known (the hold may come first) */
	private keep(): void {
		const held = this.holding.hold === 'held';
		if (this.status !== 'connected' || (held && !this.client)) return;
		keepHeld(store(), held ? (this.holding.camera ?? null) : null, held ? this.client : null);
	}

	claim = (camera: string) => this.link.claim(camera);
	leave = () => {
		this.recording = false;
		this.link.leave();
	};
	/** Record / Stop: the editor records the take of the camera this phone holds */
	record = () => {
		this.recording = !this.recording;
		this.link.link.record(this.recording);
	};
	recenter = () => this.link.link.recenter();

	close(): void {
		this.hand.close();
		this.link.link.close();
	}
}
