/**
 * What an app sees of the XR scope of the spore network (#763 step 4, #482): the types of `./network`, with no import of
 * OSCT's files (as reader-api.ts for `./reader`). src/network.ts is the code and must fit these declarations.
 */
import type { Spores } from '@scutoons/api';

/**
 * One level of an XR experience's logic as the spore network's weave: OSCT's projection (editor/src/lib/logic/project.ts)
 * of the experience document (`experience:<id>`: its configuration and plugins), translated to the contract.
 * `context`: the level's address – `experience:<id>` (the whole experience), `…/group:<g>`, `…/scene:<s>`,
 * `…/scene:<s>/target:<t>` or `…/scene:<s>/target:<t>/node:<path>` (path `1.0`); an unknown one falls back to the experience.
 */
export declare function projectXr(document: unknown, context: string): Spores.Weave;

export type XrWireEdit =
	| { kind: 'weave'; from: Spores.End; to: Spores.End }
	| { kind: 'cut'; thread: string }
	| { kind: 'reconnect'; thread: string; to: Spores.End };

export type XrWireResult = { ok: false; reason: string } | { ok: true; configuration: Record<string, unknown>; targets: string[] };

/** Apply a wire edit as one set of changes to this experience's configuration. */
export declare function editXrWire(document: unknown, context: string, edit: XrWireEdit): XrWireResult;

export type XrInspectorSpore = Spores.Spore & {
	parameterFields: Record<string, { at: (string | number)[]; kind: 'number' | 'bool' | 'text' | 'color' | 'readonly'; value: string | number | boolean }>;
};

export declare function xrInspectorSpore(document: unknown, scene: string, target: string, path: number[]): XrInspectorSpore | null;
export type XrFaceResult = { ok: false; reason: string } | {
	ok: true;
	configuration: Record<string, unknown>;
	sporeFaces: Record<string, Spores.Faces>;
	targets: string[];
};

export declare function editXrInspectorFace(document: unknown, scene: string, target: string, path: number[], face: Spores.Faces | null): XrFaceResult;
