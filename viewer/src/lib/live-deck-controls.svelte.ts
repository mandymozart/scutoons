// The browser deck's controls as page state (#209): the selection, MIDI learn and Web MIDI, the sensors, the mappings per
// deck – a thin layer over @scutoons/live-deck's Hands (deck-space's controls, wasm); the logic stays in Rust.
import { Hands, MotionGate, CameraGate, PlaceGate, cameraTracker, connectMidi, midiSupported, pollPad, sensorCore, type MidiLink, type MotionSample, type PadSink, type Spec } from '@scutoons/live-deck';
import { cameraWorker } from './deck-camera-worker.ts';
import { m } from '$lib/paraglide/messages.js';

export class DeckControlsState {
	hands: Hands | null = $state.raw(null);
	onSelect: (name: string) => void = () => {}; // the being rings what the panel selects (SpaceView.select)
	onMotionSample?: (sample: MotionSample) => void; // #1214: one sample for the sound engine's device bus
	selection = $state('');
	learn = $state(false);
	learning = $state('');
	midiStatus = $state('');
	motionState = $state(''); // #1214/#1215: the sensor gates' last answers; the panel names 'denied' / 'unavailable'
	placeState = $state(''); cameraState = $state('');
	private tick = $state(0); // bumped when the mappings change: the knobs re-read their labels
	private midi: MidiLink | null = null;
	private motion = new MotionGate(); private place = new PlaceGate(); private camera = new CameraGate();
	/** #228: a Gamepad API pad on the two sticks and the selection (A / Y cycle it – the core's rules) */
	private readonly pad: PadSink = {
		stickDown: (side) => this.hands?.stickDown(side),
		stickMove: (side, dx, dy) => this.hands?.stickMove(side, dx, dy),
		stickUp: (side) => this.hands?.stickUp(side),
		selected: () => this.choose(this.hands?.c.selection() ?? '', true)
	};
	/** once a frame (the page's loop): the motion and camera samples since the last frame, then the connected pad */
	poll() {
		const hands = this.hands;
		if (!hands) return;
		for (const reading of this.motion.takeReadings()) { hands.motion(reading.sample); this.onMotionSample?.(reading.sample); }
		for (const reading of this.camera.takeReadings()) hands.camera(reading.sample);
		pollPad(hands.c, typeof navigator !== 'undefined' && navigator.getGamepads ? navigator.getGamepads() : [], this.pad);
	}

	/** #191: the deck's knobs changed (a rig's, or the deck's own scene's again) – the sticks and the selection follow */
	useParams(specs: Record<string, Spec>, sticks: [string, string][] | null, controls = '') {
		this.hands?.useParams(specs, sticks, controls); this.selection = this.hands?.selection ?? ''; this.tick++;
	}

	/** the panel's line: what the sticks drive now (the core's) */
	readonly line = $derived.by(() => {
		void this.selection;
		void this.tick;
		return this.hands?.c.selection_line(m['live_deck.being'](), m['live_deck.master']()) ?? '';
	});

	/** the knob that owns the sticks (its path, "" none) */
	readonly knob = $derived.by(() => {
		void this.selection;
		return this.hands?.c.knob() ?? '';
	});

	labels = (side: number) => [...(this.hands?.c.stick_labels(side) ?? [])];
	mapped = (path: string) => (this.tick >= 0 && this.hands ? this.hands.mapped(path) : '');

	/** select by name: a tap on the being (`fromPanel` false) or a knob in the panel – the being rings that */
	choose(name: string, fromPanel: boolean) {
		if (!this.hands) return;
		this.hands.select(name);
		this.selection = this.hands.selection;
		if (fromPanel) this.onSelect(name);
	}

	/** a knob tapped in the panel: it owns the sticks; in MIDI learn it waits for a controller */
	pick = (path: string) => {
		if (this.learn && this.hands) { this.hands.learn(path); this.learning = path; }
		this.choose(`knob:${path}`, true);
	};

	toggleLearn = () => {
		this.learn = !this.learn;
		if (this.learn) void this.startMidi();
		else {
			this.hands?.learn('');
			this.learning = '';
		}
	};

	/** the being's mappings (per deck = per character until a preset carries them, #191); MIDI on if it has any */
	load(character: string) {
		if (!this.hands) return;
		this.hands.load(character);
		this.tick++;
		if (this.hands.problems.length) this.midiStatus = m['live_deck.midi_problems']({ lines: this.hands.problems.join(' · ') });
		if (this.hands.text) void this.startMidi();
	}

	/** #321: every message to the deck's clock too (its MIDI clock in reads the clock's among them) */
	onClockMidi: ((data: Uint8Array, timeStamp: number) => void) | null = null;

	private onMidi = (data: Uint8Array, timeStamp: number) => {
		this.onClockMidi?.(data, timeStamp);
		if (this.hands?.midi(data)?.learned) {
			this.learning = '';
			this.tick++;
		}
	};

	/** #321: bytes to every MIDI output at the page's `atMs` (the deck's clock out) – once MIDI is started */
	midiSend(bytes: number[], atMs: number) {
		this.midi?.send(bytes, atMs);
	}

	/** #1214/#1215: the deck's Start tap is the sensors' one prompt; the readings wait for the frame tick (U13: the tracker worker is classic, a fresh one per start) */
	startSensors = async (source: string | URL) => {
		const core = sensorCore(source), place = this.place.start(this.hands?.text, core);
		const camera = this.camera.start(this.hands?.text, source, undefined, { tracker: cameraTracker(cameraWorker()) });
		this.motionState = await this.motion.start(this.hands?.text, core);
		this.placeState = await place;
		this.cameraState = await camera;
	};
	async startMidi() {
		if (this.midi) return;
		if (!midiSupported()) {
			this.midiStatus = m['live_deck.midi_none']();
			return;
		}
		const line = (l: string[]) => (l.length ? m['live_deck.midi_inputs']({ inputs: l.join(', ') }) : m['live_deck.midi_no_inputs']());
		try {
			this.midi = await connectMidi(this.onMidi, (l) => (this.midiStatus = line(l)));
			this.midiStatus = line(this.midi.inputs());
		} catch (e) {
			this.midiStatus = m['live_deck.midi_denied']({ reason: (e as Error).message ?? String(e) });
		}
	}

	close() {
		// no pad: the sticks that were down go up
		if (this.hands) pollPad(this.hands.c, [], this.pad);
		this.midi?.close();
		this.motion.close(); this.place.close(); this.camera.close();
		this.hands?.c.free?.();
	}
}
