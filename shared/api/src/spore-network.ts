// GENERATED from server/schema/api/spore-network.schema.json by server/schema/generate.ts – edit the source, run `npm run generate`.
// One level of the spore network as a weave (#763, agents/research/redesign/NETWORK.md §4; owner 2026-11-21: the tab is "Spores", connecting is "weaving"): the spores and threads a scope's projector computes from its documents, drawn by every canvas – the creator's Spores tab, the native deck editor, the Reception tab, the MCP. The documents stay the truth; a weave is never stored (only its canvas). Each scope's projector lives where that scope's rules live (story: shared/content; XR: the OSCT logic package; show and rig: the Rust core). Edit this file, run `npm run generate` (server/schema/generate.ts writes the Rust and TS types), commit the outputs; spore-network.vectors.json holds the weaves every language reads. The `Gesture` union (#1210) is the widget's wire: what the canvas's widget (deck-spores in wasm, deck/spores-web/src/lib.rs) hands its host, the page reads with these types.
/** What travels on a port or thread – deck-kit's one signal table (deck/kit/src/base/signal.rs, owner 2026-11-17 [design]): its shapes and colours draw every port and thread. OSCT's `value` is `control`, its `node` is `address`, its `media` is `picture`. `job` is a run that starts, progresses and ends (a generation, a night run, a publish); `asset` is a reference to a Library asset of any kind (a picture that arrived, an approved text) – owner 2026-11-21: spores get job and asset signals. */
export type Signal = 'event' | 'control' | 'clock' | 'audio' | 'picture' | 'address' | 'vote' | 'scene' | 'far' | 'job' | 'asset';

/** Which documents a weave projects: `story` chapters and toons, `xr` experiences, `show` rows and cells, `rig` rigs and instruments, `scene` deck scenes, `creator` the creator's own events that can trigger spores (a night run, a publish, a draft saved, a job triggered, a picture arriving in another spore, a budget authorized, a Kanon text or script approved, a storyboard cut, a chapter's status changed – owner 2026-11-21), `network` the spore network's levels above them all. Only a projector writes it: a canvas never asks it what kind it is, it is opened with a `Startup` (#1204). */
export type Scope = 'story' | 'xr' | 'show' | 'rig' | 'scene' | 'creator' | 'network';

/** The driver that runs a spore (the runtimes): the `reader` (the VN runner), `xr` (OSCT's engine in the reader), the `conductor`, a `deck` (the engine, its own audio context), the `server` (jobs, generations), the `editor` (authoring-time nodes only, never at reading time). */
export type Driver = 'reader' | 'xr' | 'conductor' | 'deck' | 'server' | 'editor';

/** A spore's family – how a canvas draws it and what a gesture may do. `container` can be entered (a chapter, a group, a row, a cell, a track); `world` comes from outside the level with an image of its origin (MIDI, clock, carrier bag, VN state); `free` lives only in the canvas (a reference, a generation, a manual instruction – OSCT L11–L13); `far` is a stub's far end. */
export type Family = 'event' | 'rule' | 'action' | 'variable' | 'entity' | 'scene' | 'plugin' | 'container' | 'sound' | 'world' | 'free' | 'far';

export type Direction = 'in' | 'out';

/** How a thread crosses runtimes: `same` (one runtime), `relay` (the Live relay), `navigation` (the reader moves to another place), `savegame` (a variable or item read elsewhere). */
export type Transport = 'same' | 'relay' | 'navigation' | 'savegame';

/** What a port connects to: `cyber` (devices, modules, the engine – called a port) or `organic` (beings, characters, living matter – called a pore). Only the word and the look differ; the signal decides what may connect. */
export type Matter = 'cyber' | 'organic';

/** One step of the breadcrumb, root first. */
export interface Level {
	/** The level's address in the one grammar (rig/address.rs), e.g. `chapter:sandbox/1/2`. */
	address: string;
	label: string;
}

export interface Port {
	id: string;
	label: string;
	signal: Signal;
	dir: Direction;
	/** Several edges may meet here (a multi-in socket). */
	many?: boolean;
	/** Unused and folded behind the node's `+`. */
	hidden?: boolean;
	matter?: Matter;
}

export type InterfaceAccepts = 'one' | 'many';

export type CarriedKind = 'video' | 'still' | 'scene' | 'text' | 'reference';

export interface InterfaceItem {
	id: string;
	label: string;
	signal: Signal;
	dir: Direction;
	/** Concrete kinds carried by this item. An outlet declares one kind. An inlet may list alternatives. Omit for a signal without a more specific kind. */
	kinds?: CarriedKind[];
	min?: number;
	max?: number;
	default?: number;
	value?: number;
	unit?: string;
	/** The item's own text, where it holds one instead of a number: a prompt spore's prompt (#1177), read through the core's text engine in its PROMPT dialect, or Frame's and Render's look (#1224). Omit for an item without a text. */
	text?: string;
	/** An inlet the run can go without (#1178, MASTERS rule 9: a hand-drawn sketch for a shot): unwired, the spore gets an empty input and the canvas still runs. Omit for a required inlet; only an In item may set it. */
	optional?: boolean;
	/** Signals this inlet also takes, in place of its own: an answer's vote feeds a value, a job ends a run (#1206). Omit for an inlet that takes only its own signal; only an In item may list them. */
	also?: Signal[];
	accepts: InterfaceAccepts;
}

export interface Interface {
	items: InterfaceItem[];
}

export type Control = 'scrub' | 'pills' | 'toggle' | 'button' | 'knob' | 'wave' | 'scope' | 'level' | 'steps';

export interface FaceEntry {
	item: string;
	port: boolean;
	control?: Control;
	anchor?: string;
}

export interface Faces {
	spore?: FaceEntry[];
	inspector?: FaceEntry[];
	body: FaceEntry[];
}

/** A spore: one thing of a level – a group, a rule, a cell, a module, a generator. Its `kind` is its spore type, registered by a scope's projector, a plugin, a component or a module. */
export interface Spore {
	/** Unique within the view. */
	id: string;
	/** The spore type. */
	kind: string;
	family: Family;
	label: string;
	detail?: string;
	/** The clearance a member must hold for this spore to run (a paid spore's, #1147); none: any member may.
A spore made from an add row keeps the row's clearance here, so a canvas can say what one costs to run. */
	clearance?: string;
	/** What the spore is, in the one grammar. */
	address: string;
	driver: Driver;
	interface?: Interface;
	faces?: Faces;
	ports: Port[];
	/** The address of the level a double-click opens; none: a leaf. */
	enter?: string;
	/** True when the scope offers an editor for this spore's address. */
	canOpenEditor?: boolean;
	/** An asset reference for the spore's image (a world spore's origin, a preview). */
	picture?: string;
	/** The document field that stores this spore; none: derived by the projector. */
	home?: Home;
}

/** One end of a thread: a spore and one of its ports. */
export interface End {
	spore: string;
	port: string;
}

/** The one document field that holds a thread or a spore: an edit is an op on it. None on a thread: derived (a by-name join, a computed link). */
export interface Home {
	/** The document's address, e.g. `rig:crow`, `chapter:sandbox/1/2`, `show:demo`. */
	doc: string;
	/** A JSON pointer into the document. */
	path: string;
}

/** A thread woven between two spores' ports. */
export interface Thread {
	id: string;
	from: End;
	to: End;
	signal: Signal;
	label?: string;
	home?: Home;
	crosses?: Transport;
	/** A bundle of this many threads of one kind between one pair. */
	count?: number;
}

export interface StubBus {
	label: string;
	channels?: number;
}

/** A cable that leaves the level. Its local item is named directly or by the from end of its thread for out and the to end for in. */
export interface Stub {
	/** The thread's id; its spore at the level's edge is a `far` spore. */
	thread: string;
	side: Direction;
	/** The outside address of a non-audio stub. */
	far?: string;
	label: string;
	signal: Signal;
	bus?: StubBus;
	local?: End;
	crosses?: Transport;
}

export type Severity = 'error' | 'warning';

export interface Problem {
	/** A spore's or a thread's id. */
	at: string;
	severity: Severity;
	text: string;
}

export interface Group {
	id: string;
	label: string;
	/** `#rrggbb`. */
	colour?: string;
	/** The spores it frames – the one place a spore's group is kept. */
	spores: string[];
	folded?: boolean;
}

export interface Note {
	id: string;
	text: string;
	/** Who wrote it (the member's name). */
	author?: string;
	/** The spore it sits beside; none: after the weave. */
	near?: string;
}

export interface Point {
	x: number;
	y: number;
}

/** Authoring data beside the documents, never played – the shape deck-show keeps per row (deck/show/src/canvas.rs): groups, notes, spores folded (true) or opened (false) by hand over how they come, positions placed by hand (rem) over the auto layout. */
export interface Canvas {
	groups?: Group[];
	notes?: Note[];
	/** By spore id: folded (true) or opened (false) by hand; none: as it comes. */
	folded?: Record<string, boolean>;
	placed?: Record<string, Point>;
}

/** One level of the spore network: its spores, the threads woven between them, the threads that leave it. */
export interface Weave {
	scope: Scope;
	/** The level's address. */
	context: string;
	/** The toons this canvas is opened on. */
	toons?: string[];
	levels: Level[];
	spores: Spore[];
	threads: Thread[];
	stubs: Stub[];
	problems: Problem[];
	canvas?: Canvas;
	/** The document and the pointer that store this level; none: a projection no document stores as such. */
	home?: Home;
}

/** A spore the canvas is opened with: an in spore that feeds it (a slot's source) or an out spore it ends in (a slot's output, a rig's outlet, a row's fire). Its id is the spore's on the canvas; its one item says what it carries. */
export interface Required {
	id: string;
	label: string;
	/** What the spore is, in the one grammar; omit when it is the canvas's own (an output). */
	address?: string;
	item: InterfaceItem;
	/** The canvas cannot take it off. */
	locked?: boolean;
}

/** The member's rights on this canvas. */
export interface Who {
	/** The member may change what the canvas's home stores. */
	edit: boolean;
}

/** The facts a canvas is opened with (#1204): nothing past opening asks what kind of canvas it is. */
export interface Startup {
	/** The address the canvas is opened on: a slot, a rig level, a show's row. */
	on: string;
	requires: Required[];
	home: Home;
	/** This use shares a weave whose home is elsewhere. */
	instance?: boolean;
	who: Who;
}

/** A line of a spore's menu as the core lists it (deck-spores menu.rs): its id, its words, whether it can be done now. */
export interface MenuAction {
	id: string;
	label: string;
	enabled: boolean;
}

/** A row of the canvas's add menu (deck-spores menu.rs `add_rows`): what adding it would do, its family, and why it cannot be added now (null: it can). */
export interface AddAction {
	id: number;
	label: string;
	detail: string;
	family: string;
	reason: string | null;
}

/** One spore carried to a place: the canvas rems the host writes into the document's placed places. */
export interface SporeMove {
	spore: string;
	at: Point;
}

/** The wire an added spore brings with it (deck-protocol spore_checks.rs `SporeJoin`): from which end it comes, into which inlet. */
export interface SporeJoin {
	from: End;
	inlet: string;
}

/** One of a spore's connections as the Inspector lists it (deck-spores weave.rs `connections`): in or out, the spore's own port, the far end as a person reads it, and where it goes – a spore of this level, or a far address to follow. */
export interface Connection {
	dir: Direction;
	port: string;
	far: string;
	spore?: string;
	address?: string;
}

/** Which version of a spore's results a canvas shows (deck-spores results/pick.rs `Policy`): `latest` (the newest), `manual` (picked by hand), `condition` (the first that meets one), `judge` (a judge spore decides). */
export type PickPolicy = 'latest' | 'manual' | 'condition' | 'judge';

/** An edit of a canvas's results (deck-spores results/edit.rs `Command`), named by its `op`. */
export type ResultCommand =
	/** Move these results by this many canvas units. */
	| { op: 'move'; ids: string[]; dx: number; dy: number }
	/** Group these results. */
	| { op: 'group'; ids: string[] }
	/** Pick this result by hand. */
	| { op: 'pick'; id: string }
	/** Delete this result. */
	| { op: 'delete'; id: string }
	/** Fold this result. */
	| { op: 'fold'; id: string }
	/** Ungroup this group. */
	| { op: 'ungroup'; id: string }
	/** Change which version of the results the canvas shows. */
	| { op: 'policy'; policy: PickPolicy };

/** What the canvas's widget hands its host (#1210): one gesture of deck-spores input.rs, a menu with the core's lines, a wiring the host carries out, or an edit of the results. The widget decides; the host does what only it can do to its documents. */
export type Gesture =
	/** Open a level on the breadcrumb path. */
	| { kind: 'level'; address: string }
	/** Open the address in its editor. */
	| { kind: 'openEditor'; address: string }
	/** Open a spore's inside. */
	| { kind: 'enter'; address: string }
	/** Follow the address carried by a border row. */
	| { kind: 'follow'; address: string }
	/** A control's value set. */
	| { kind: 'set'; spore: string; item: string; value: number }
	/** A spore's held text pressed (Frame's or Render's look): the host offers what it may become. */
	| { kind: 'text'; spore: string; item: string }
	/** A button pressed. */
	| { kind: 'fire'; spore: string; item: string }
	/** Fold or open a spore, or a group's pill (`group:<id>`). */
	| { kind: 'fold'; spore: string }
	/** Group these spores. */
	| { kind: 'group'; spores: string[] }
	/** A note beside this spore (null: after the weave), to be typed. */
	| { kind: 'note'; near: string | null }
	/** A group's label to be typed, by its index in the canvas. */
	| { kind: 'renameGroup'; group: number }
	/** A group's colour to change, by its index in the canvas. */
	| { kind: 'recolourGroup'; group: number }
	/** A group to fold, by its index in the canvas. */
	| { kind: 'foldGroup'; group: number }
	/** A note to be typed, by its index in the canvas. */
	| { kind: 'editNote'; note: number }
	/** A port pressed: a thread starts or lifts there. */
	| { kind: 'takePort'; spore: number; outlet: boolean; port: number }
	/** A spore pressed at `at`: the host may carry it. */
	| { kind: 'takeSpore'; spore: string; at: number[] }
	/** Spores carried and let go: each to its place (canvas rems), for the host that owns the document to write. */
	| { kind: 'move_spores'; moves: SporeMove[] }
	/** A spore's inside to fetch (the level at `address`) and hand back to unfold in place. */
	| { kind: 'unfold'; spore: string; address: string }
	/** A change asked of this spore was refused: `text` says why. */
	| { kind: 'refused'; spore?: string; text: string }
	/** A spore's menu to open at `at` (its lines as the core lists them). */
	| { kind: 'menu'; spore: string; at: number[]; actions: MenuAction[] }
	/** The add menu to open at `at` (its rows as the provider offers them). */
	| { kind: 'addMenu'; menu: number; at: number[]; actions: AddAction[] }
	/** The spore chosen from the add menu, with the wire it brings (null: none). */
	| { kind: 'add_spore'; spore_kind: string; wire: SporeJoin | null }
	/** A thread woven from one end to another. */
	| { kind: 'weave'; from: End; to: End }
	/** A thread cut. */
	| { kind: 'cut'; thread: string }
	/** A thread reconnected to another end. */
	| { kind: 'reconnect'; thread: string; to: End }
	/** An edit of the results the canvas's home stores, carried out by the host that owns the document. */
	| { kind: 'result_edit'; home: string; level: string; command: ResultCommand };
