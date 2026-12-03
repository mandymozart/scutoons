// A chapter's webtoon scenes as one list (unification MODEL.md §2): the story scenes in reading order, each with its
// representations of kind `webtoon`. The reader is served only the webtoon scenes the webtoon picks, in the order of its
// picks (the server resolves, deck-core places.rs `webtoon_scenes` is the rule), so there this list is the reading order;
// on a stored chapter (the creator) it is every webtoon scene the chapter holds, in story order.
import type { Path } from './paths.ts';

/** where a webtoon scene lives in its chapter: its story scene's and its own index, and its JSON path */
export interface WebtoonSpot<W = Record<string, unknown>> {
	/** the webtoon scene */
	scene: W;
	/** index of its story scene in `scenes` */
	story: number;
	/** index in its story scene's `representations` */
	rep: number;
	/** `['scenes', story, 'representations', rep]` */
	path: Path;
}

type StoryLike = { scenes?: readonly unknown[] | null } | null | undefined;

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null && !Array.isArray(v);

/** every webtoon scene of the chapter with its place, in story order */
export function webtoonSpots<W = Record<string, unknown>>(chapter: StoryLike): WebtoonSpot<W>[] {
	const out: WebtoonSpot<W>[] = [];
	(Array.isArray(chapter?.scenes) ? chapter.scenes : []).forEach((s, story) => {
		if (!isObj(s) || !Array.isArray(s.representations)) return;
		s.representations.forEach((r, rep) => {
			if (isObj(r) && r.kind === 'webtoon') out.push({ scene: r as W, story, rep, path: ['scenes', story, 'representations', rep] });
		});
	});
	return out;
}

/** the chapter's webtoon scenes, in story order (the reading order of a served chapter) */
export function webtoonScenes<W = Record<string, unknown>>(chapter: StoryLike): W[] {
	return webtoonSpots<W>(chapter).map((s) => s.scene);
}

/**
 * A path into the chapter document → the index of the webtoon scene it lies in and the rest of the path inside it
 * (`['scenes', 2, 'representations', 1, 'slices', 3]` → `{ index, rest: ['slices', 3] }`); null outside every webtoon scene.
 */
export function webtoonAt(chapter: StoryLike, path: readonly (string | number)[]): { index: number; rest: Path } | null {
	if (path[0] !== 'scenes' || path[2] !== 'representations') return null;
	const index = webtoonSpots(chapter).findIndex((s) => s.story === Number(path[1]) && s.rep === Number(path[3]));
	return index < 0 ? null : { index, rest: path.slice(4) as Path };
}
