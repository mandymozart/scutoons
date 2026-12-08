// canvas-view.ts: the driver's seam on a story slot's canvas (#1186) as space-web's `story_canvas` hands it over – JSON
// in and out. No rule here: what a canvas is, what a run gets, what refuses it and what a write changes are deck-spores'
// `results::story::driver`. Used by the MCP (Node), where the owner's own AI drives a canvas (MASTERS.md §7 decision 2).

/** space-web's `story_canvas` export */
export interface CanvasExports {
	story_canvas(chapter: string, address: string, request: string): string;
}

/** a slot of the chapter: its story scene and representation path */
export interface CanvasSlot {
	scene: string;
	representation: string;
}

/** one driver request (deck-spores `driver::Request`); `fire` = an event spore's outlet, default the "by hand" one */
export type CanvasRequest =
	| { op: 'slots' }
	| ({ op: 'view' } & CanvasSlot)
	| ({ op: 'inputs'; fire?: { spore: string; port: string }; shot?: string } & CanvasSlot)
	| ({ op: 'set_own'; name: string; part?: string; text: string } & CanvasSlot)
	| ({ op: 'clear_own'; name: string; part?: string } & CanvasSlot)
	| ({ op: 'drive'; fire?: { spore: string; port: string }; shot?: string; takes: CanvasTake[] } & CanvasSlot)
	| ({ op: 'pick'; run: number; take?: number } & CanvasSlot)
	/** a master's draft as the slot's instance, without a pin */
	| ({ op: 'take_master'; master: unknown } & CanvasSlot)
	/** a master's published version (its scene-content `placements` entry) as the slot's instance, pinned to it; on a slot
	 *  that follows this master already the answer is its `review` until every change is answered */
	| ({ op: 'take_version'; placement: unknown; answers?: CanvasAnswers } & CanvasSlot)
	| ({ op: 'clone' } & CanvasSlot)
	| ({ op: 'edit'; command: unknown } & CanvasSlot)
	| ({ op: 'take_back'; at?: string[]; spore?: string; thread?: string } & CanvasSlot)
	/** a Library master's weave changed at its home (the chapter is not read: pass null) */
	| { op: 'edit_master'; master: unknown; command: unknown }
	/** a master added to or taken out of a bundle, against the universe's other bundles and the masters there are */
	| { op: 'bundle_master'; bundle: unknown; master: string; add: boolean; others: unknown[]; masters?: string[] }
	/** a run for one shot of a blocked scene merged into the picked version (deck-space shot_run::write_shot) */
	| { op: 'merge_shot'; picked: unknown; shot: string; run: unknown }
	/** a new canvas for the slot, its output locked to what the slot takes */
	| ({ op: 'weave' } & CanvasSlot)
	/** the slot's canvas kept as the master `generator:<id>` in `bundle`; the answer carries the master and the bundle */
	| ({ op: 'new_master'; id: string; name: string; bundle: unknown; others: unknown[]; masters: string[] } & CanvasSlot)
	/** a new bundle named `name` among the universe's `others` (the chapter is not read: pass null) */
	| { op: 'new_bundle'; name: string; others: unknown[] }
	/** a slot that holds nothing starts as an instance of its bundle's master, pinned to `placement` */
	| ({ op: 'start'; placement: unknown } & CanvasSlot)
	/** an event spore's play in the app (the built-in Frame makes its still here); answers `refusals`, `picked`, `shown` */
	| ({ op: 'press'; fire?: { spore: string; port: string }; shot?: string } & CanvasSlot);

/** a master's review answered: single changes by their place, and what becomes of the `rest` (left out: they wait) */
export interface CanvasAnswers {
	changes?: { at: string[]; take: boolean }[];
	rest?: boolean;
}

/** a run's result as the driver hands it: a work it made (passed / rejected) or why it failed */
export type CanvasTake = { passed: { work: string; preview: string | null } } | { rejected: { work: string; preview: string | null } } | { failed: string };

/** a write's answer: the changed chapter document to save as a new draft, and what the write adds */
export interface CanvasWritten {
	changed: boolean;
	doc: unknown;
	[extra: string]: unknown;
}

export interface CanvasView {
	/** a read's view, or a write's `{ changed, doc, … }`; throws the core's sentence when it refuses */
	ask(chapter: unknown, address: string, request: CanvasRequest): Record<string, unknown> | unknown[];
}

export function canvasView(mod: CanvasExports): CanvasView {
	return { ask: (chapter, address, request) => JSON.parse(mod.story_canvas(JSON.stringify(chapter), address, JSON.stringify(request))) };
}
