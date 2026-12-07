// The slice text boxes' lettering laid out by the core (#1112): sequence-web's `Lettering`, the same
// deck-story Parley engine the Story cells raster. The reader keeps drawing DOM text (screen
// readers, search); the core only says where the lines break and how far a fixed box shrinks, so
// Story and the reader set a box the same. No provider yet = the boxes wrap like before.

export interface LetteringLine {
	text: string;
	x: number;
	y: number;
	w: number;
	h: number;
}

export interface LetteringSet {
	/** the shrink a fixed box applied (1 … 0.8): the drawn size is `px` of the slice asked for */
	fit: number;
	px: number;
	lineHeight: number;
	pad: [number, number];
	content: [number, number];
	lines: LetteringLine[];
}

/** one slice `dialog` entry as JSON (text the evaluated string), the slice's stored size: its set, null = no box */
export type LetteringFn = (dialogJson: string, w: number, h: number) => LetteringSet | null;

let provided = $state<LetteringFn | null>(null);

/** the app hands the core over once its wasm is there (the boxes lay out again when it lands) */
export function provideLettering(fn: LetteringFn | null) {
	provided = fn;
}

export function lettering(): LetteringFn | null {
	return provided;
}
