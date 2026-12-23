// The sequence core in the reader (unification C2): deck-sequence as wasm (deck/sequence-web, viewer/static/live/,
// `npm run build:wasm -w shared/live-deck -- --sequence`). The chapter's first page never waits for it: it is fetched
// once per page after the first screen is there (lib/lookahead.ts), at idle, and the chapter's sequence is built on it.
// It answers where the chapter goes next and what to prepare; the core decides, this file only moves the JSON.
import { WASM_BASE } from './live-deck.ts';

/** what `next()` leads to: a step of this chapter, another sequence's address, or nothing */
export type To = { step: number } | { away: string } | 'end';

export interface Next {
	to: To;
	/** which rule answered: the chain's authored end, the reading order, the chapter's own end */
	why: 'authored' | 'order' | 'sequenceEnd';
	auto: boolean;
}

/** what to load (nearest first), hold and free around the reader's step; `away` lies within the budget elsewhere */
export interface Window {
	prepare: number[];
	keep: number[];
	release: number[];
	away: string | null;
}

/** sequence-web's ChapterSequence, as wasm-bindgen exports it */
interface CoreChapter {
	sequence(): string;
	step(id: string): number | undefined;
	next(at?: number): string;
	window(at: number, ahead: number, behind: number, held: Uint32Array): string;
	free(): void;
}

/** sequence-web's Lettering (#1112): the slice text boxes' layouts, the same core the Story cells draw */
interface CoreLettering {
	set(dialog: string, w: number, h: number): string;
	free(): void;
}

export interface RevealBinding {
	placement: string | null;
	event: string | null;
	boxId: string;
}

export interface SequenceModule {
	reveal_bindings(group: string, event?: string, placement?: string): string;
	ChapterSequence: new (chapter: string) => CoreChapter;
	Lettering: new () => CoreLettering;
}

/** one Lettering on the module: `(dialogJson, w, h) → the laid-out set or null`, for the reader's
 *  `provideLettering` — the caller frees it with the page */
export function letteringFn(mod: SequenceModule): { fn: (dialog: string, w: number, h: number) => unknown | null; free: () => void } {
	const core = new mod.Lettering();
	return {
		fn: (dialog, w, h) => {
			const out = core.set(dialog, w, h);
			return out ? JSON.parse(out) : null;
		},
		free: () => core.free()
	};
}

/** the reader's chapter as served: its number and story scenes are what the core reads */
export interface ServedChapter {
	number: number;
	language?: string;
	scenes?: readonly { id: string; title?: string }[] | null;
	nextChapter?: number;
}

function coreChapterJson(chapter: ServedChapter): string {
	const scenes = (chapter.scenes ?? []).map((scene) => {
		if (typeof scene.title !== 'string') return scene;
		// The API resolves the title for this locale. The core's story type carries titles by locale.
		if (!chapter.language) throw new Error('The served chapter has a localized title without a language');
		return { ...scene, title: { [chapter.language]: scene.title } };
	});
	return JSON.stringify({ number: chapter.number, scenes, nextChapter: chapter.nextChapter });
}

/** One chapter's sequence on the core. */
export class ReaderSequence {
	private readonly core: CoreChapter;
	private readonly steps: { id: string }[];

	constructor(core: CoreChapter) {
		this.core = core;
		this.steps = (JSON.parse(core.sequence()) as { steps: { id: string }[] }).steps;
	}

	label(at: number): string | undefined {
		return this.steps[at]?.id;
	}

	/** the step a webtoon scene is, by its id */
	step(id: string): number | null {
		return this.core.step(id) ?? null;
	}

	/** what follows step `at` (none: the reader stands on no step yet) */
	next(at?: number): Next {
		return JSON.parse(this.core.next(at)) as Next;
	}

	window(at: number, budget: { ahead: number; behind: number }, held: readonly number[] = []): Window {
		return JSON.parse(this.core.window(at, budget.ahead, budget.behind, Uint32Array.from(held))) as Window;
	}

	free() {
		this.core.free();
	}
}

const modules = new Map<string, Promise<SequenceModule>>();
const failures = new Map<string, number>();

/** sequence-web from `base` (sequence_web.js + sequence_web_bg.wasm), once per page; `wasm`: its bytes (Node can't
 *  fetch a file URL) */
export function loadSequenceCore(base: string = WASM_BASE, wasm?: BufferSource): Promise<SequenceModule> {
	let m = modules.get(base);
	if (!m) {
		const attempt = failures.get(base) ?? 0;
		let timer: ReturnType<typeof setTimeout>;
		const timeout = new Promise<never>((_, reject) => { timer = setTimeout(() => reject(new Error('Sequence module load timed out')), 15000); });
		modules.set(base, (m = Promise.race([load(base, wasm, attempt), timeout]).finally(() => clearTimeout(timer))));
		m.catch(() => { modules.delete(base); failures.set(base, attempt + 1); });
	}
	return m;
}

async function load(base: string, wasm: BufferSource | undefined, attempt: number): Promise<SequenceModule> {
	const mod = (await import(/* @vite-ignore */ `${base}sequence_web.js${attempt ? `?retry=${attempt}` : ''}`)) as SequenceModule & {
		default: (o: { module_or_path: string | BufferSource }) => Promise<unknown>;
	};
	await mod.default({ module_or_path: wasm ?? `${base}sequence_web_bg.wasm` });
	return mod;
}

export interface SequenceTiming {
	/** resolves once the chapter's first screen is there (lookahead.ts `whenFirstScreen`) */
	firstScreen: () => Promise<void>;
	/** runs `fn` when the page is idle */
	idle: (fn: () => void) => void;
	load: () => Promise<SequenceModule>;
	signal?: AbortSignal;
}

/** The chapter's sequence, built on the core once the first screen is there; null when the core could not load or
 *  the chapter does not read (the reader goes on without it). */
export async function chapterSequence(chapter: ServedChapter, timing: SequenceTiming): Promise<ReaderSequence | null> {
	await timing.firstScreen();
	if (timing.signal?.aborted) return null;
	await new Promise<void>((resolve) => timing.idle(resolve));
	if (timing.signal?.aborted) return null;
	try {
		const { ChapterSequence } = await timing.load();
		if (timing.signal?.aborted) return null;
		return new ReaderSequence(new ChapterSequence(coreChapterJson(chapter)));
	} catch (e) {
		console.warn('the sequence core is not there', e);
		return null;
	}
}
