// Editing a chapter's webtoon scenes as one list (the chapter tree, copy / cut / paste, a drag): the list is written
// back into the story scenes (unification MODEL.md §2). A webtoon scene keeps its story scene while it stays among its
// own; one moved or pasted elsewhere joins the story scene of the webtoon scene before it (the first: the one after it).
// What a story scene holds besides webtoon scenes stays; a story scene left with nothing is gone; a canon on a removed
// webtoon scene moves to the story scene's first representation. Whether the result is valid is the core's (`/validate`).
import { webtoonScenes, webtoonSpots } from '@scutoons/content';

type Obj = Record<string, any>;

const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v);
const isWebtoon = (r: unknown) => isObj(r) && r.kind === 'webtoon';

/** a webtoon scene in a story scene of its own: `story-<id>`, its canon and the webtoon's pick on it */
export function storySceneOf(scene: Obj, taken: ReadonlySet<string> = new Set()): Obj {
	let id = `story-${scene.id}`;
	for (let n = 2; taken.has(id); n++) id = `story-${scene.id}-${n}`;
	return { id, canon: scene.id, representations: [scene], picks: [{ by: 'webtoon', rep: scene.id }] };
}

/** adds `scene` (a webtoon scene's fields) as the last story scene, of its own */
export function addWebtoonScene(doc: Obj, scene: Obj): void {
	doc.scenes ??= [];
	doc.scenes.push(storySceneOf({ ...scene, kind: 'webtoon' }, new Set(doc.scenes.filter(isObj).map((s: Obj) => s.id))));
}

/**
 * Writes `list` – the chapter's webtoon scenes in their new order, some gone, some new (a new one gets `kind` and the
 * webtoon's pick) – back into `doc.scenes`, in place.
 */
export function writeWebtoonScenes(doc: Obj, list: readonly Obj[]): void {
	const before: Obj[] = (Array.isArray(doc.scenes) ? doc.scenes : []).filter(isObj);
	const home = new Map<Obj, Obj>();
	for (const s of webtoonSpots<Obj>(doc)) home.set(s.scene, doc.scenes[s.story]);
	const picked = new Set<Obj>();
	for (const s of before)
		for (const p of s.picks ?? []) if (p?.by === 'webtoon') for (const r of s.representations ?? []) if (r?.id === p.rep && isWebtoon(r)) picked.add(r);
	const taken = new Set(before.map((s) => s.id));
	// each scene's story scene in the new order
	const placed: Obj[] = [];
	list.forEach((scene, i) => {
		const own = home.get(scene);
		const prev = placed[i - 1];
		let story = own && (own === prev || !placed.includes(own)) ? own : (prev ?? list.slice(i + 1).map((s) => home.get(s)).find(Boolean));
		if (!story) {
			story = { ...storySceneOf(scene, taken), representations: [], picks: [] };
			taken.add(story.id);
		}
		placed.push(story);
	});
	const firstAt = new Map<Obj, number>();
	placed.forEach((s, i) => firstAt.has(s) || firstAt.set(s, i));
	const queue = [...firstAt.keys()];
	// the story scenes holding webtoon scenes take their slots in the new order; the others keep their place
	const order = before.map((s) => (firstAt.has(s) ? queue.shift()! : s));
	order.push(...queue);
	for (const s of order) {
		const mine = list.filter((_, i) => placed[i] === s);
		for (const r of mine) r.kind = 'webtoon';
		s.representations = [...(s.representations ?? []).filter((r: unknown) => !isWebtoon(r)), ...mine];
		const others = (s.picks ?? []).filter((p: Obj) => p?.by !== 'webtoon');
		s.picks = [...others, ...mine.filter((r) => picked.has(r) || !home.has(r)).map((r) => ({ by: 'webtoon', rep: r.id }))];
		if (!s.representations.some((r: Obj) => r.id === s.canon)) s.canon = s.representations[0]?.id;
	}
	doc.scenes = order.filter((s) => s.representations.length > 0);
}

/** the chapter's webtoon scenes, for edits on the list (the same objects as in `doc`) */
export function webtoonList(doc: Obj): Obj[] {
	return webtoonScenes<Obj>(doc);
}
