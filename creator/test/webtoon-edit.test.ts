// Editing a chapter's webtoon scenes as one list (lib/editor/webtoon-edit.ts): the list written back into the story
// scenes – a reorder, a move, a removal, a paste – and what a story scene holds besides webtoon scenes stays.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { addWebtoonScene, storySceneOf, webtoonList, writeWebtoonScenes } from '../src/lib/editor/webtoon-edit.ts';

type Obj = Record<string, any>;
const web = (id: string, extra: Obj = {}): Obj => ({ kind: 'webtoon', id, slices: [], ...extra });
const story = (id: string, representations: Obj[], picks: Obj[] = representations.filter((r) => r.kind === 'webtoon').map((r) => ({ by: 'webtoon', rep: r.id }))): Obj => ({
	id,
	canon: representations[0]?.id,
	representations,
	picks
});
/** the doc's story scenes in short: `story: rep rep … | pick pick …` */
const shape = (doc: Obj) =>
	doc.scenes.map((s: Obj) => `${s.id}: ${s.representations.map((r: Obj) => r.id).join(' ')} | ${s.picks.map((p: Obj) => `${p.by}:${p.rep}`).join(' ')}`);
const byId = (doc: Obj) => new Map(webtoonList(doc).map((r) => [r.id, r]));
const listOf = (doc: Obj, ...ids: string[]) => ids.map((id) => byId(doc).get(id)!);

test('a reorder inside one story scene: the story scene keeps both, in the new order, the picks follow', () => {
	const doc = { scenes: [story('s1', [web('a'), web('b')])] };
	writeWebtoonScenes(doc, listOf(doc, 'b', 'a'));
	assert.deepEqual(shape(doc), ['s1: b a | webtoon:b webtoon:a']);
	assert.equal(doc.scenes[0].canon, 'a', 'the canon stays on its scene');
});

test('a move into another story scene: it joins the story scene of the webtoon scene before it', () => {
	const doc = { scenes: [story('s1', [web('a'), web('b')]), story('s2', [web('c')])] };
	writeWebtoonScenes(doc, listOf(doc, 'a', 'c', 'b'));
	assert.deepEqual(shape(doc), ['s1: a | webtoon:a', 's2: c b | webtoon:c webtoon:b']);
	assert.deepEqual(webtoonList(doc).map((r) => r.id), ['a', 'c', 'b'], 'the reading order is the list');
});

test('a reorder of whole story scenes moves the story scenes', () => {
	const doc = { scenes: [story('s1', [web('a')]), story('s2', [web('b')]), story('s3', [web('c')])] };
	writeWebtoonScenes(doc, listOf(doc, 'c', 'a', 'b'));
	assert.deepEqual(shape(doc), ['s3: c | webtoon:c', 's1: a | webtoon:a', 's2: b | webtoon:b']);
});

test("removing a story scene's last webtoon scene: the story scene stays with its other representation, the canon moves to it", () => {
	const xr = { kind: 'scene', id: 'x3d' };
	const doc = { scenes: [story('s1', [web('a'), xr], [{ by: 'webtoon', rep: 'a' }, { by: 'xr', rep: 'x3d' }]), story('s2', [web('b')])] };
	doc.scenes[0].canon = 'a';
	writeWebtoonScenes(doc, listOf(doc, 'b'));
	assert.deepEqual(shape(doc), ['s1: x3d | xr:x3d', 's2: b | webtoon:b']);
	assert.equal(doc.scenes[0].canon, 'x3d');
	assert.equal(doc.scenes[0].representations[0], xr, 'the same object, untouched');
});

test('removing the only representation of a story scene: the story scene goes', () => {
	const doc = { scenes: [story('s1', [web('a')]), story('s2', [web('b')])] };
	writeWebtoonScenes(doc, listOf(doc, 'b'));
	assert.deepEqual(shape(doc), ['s2: b | webtoon:b']);
	writeWebtoonScenes(doc, []);
	assert.deepEqual(doc.scenes, [], 'no webtoon scene left: no story scene');
});

test('a paste of a new scene: kind webtoon, a webtoon pick, it joins the story scene before it (the first: the one after it)', () => {
	const doc = { scenes: [story('s1', [web('a')]), story('s2', [web('b')])] };
	const pasted: Obj = { id: 'n', slices: [{ image: 'x.webp' }] };
	writeWebtoonScenes(doc, [...listOf(doc, 'a'), pasted, ...listOf(doc, 'b')]);
	assert.deepEqual(shape(doc), ['s1: a n | webtoon:a webtoon:n', 's2: b | webtoon:b']);
	assert.equal(pasted.kind, 'webtoon');
	const first: Obj = { id: 'm', slices: [] };
	writeWebtoonScenes(doc, [first, ...webtoonList(doc)]);
	assert.deepEqual(shape(doc), ['s1: m a n | webtoon:m webtoon:a webtoon:n', 's2: b | webtoon:b']);
	assert.equal(first.kind, 'webtoon');
});

test('a paste into a chapter without story scenes: a story scene of its own', () => {
	const doc: Obj = { scenes: [] };
	writeWebtoonScenes(doc, [{ id: 'n', slices: [] }]);
	assert.deepEqual(shape(doc), ['story-n: n | webtoon:n']);
	assert.equal(doc.scenes[0].canon, 'n');
});

test('an unpicked webtoon scene stays unpicked after a reorder', () => {
	const doc = { scenes: [story('s1', [web('a'), web('alt')], [{ by: 'webtoon', rep: 'a' }]), story('s2', [web('b')])] };
	writeWebtoonScenes(doc, listOf(doc, 'alt', 'a', 'b'));
	assert.deepEqual(shape(doc), ['s1: alt a | webtoon:a', 's2: b | webtoon:b']);
});

test('the picks of other representations are kept', () => {
	const board = { kind: 'storyboard', id: 'sb' };
	const doc = { scenes: [story('s1', [web('a'), board, web('b')], [{ by: 'webtoon', rep: 'a' }, { by: 'storyboard', rep: 'sb' }, { by: 'webtoon', rep: 'b' }])] };
	writeWebtoonScenes(doc, listOf(doc, 'b', 'a'));
	assert.deepEqual(shape(doc), ['s1: sb b a | storyboard:sb webtoon:b webtoon:a']);
});

test('addWebtoonScene / storySceneOf: a story scene of its own, its id free', () => {
	const doc: Obj = { scenes: [story('story-a', [web('x')])] };
	addWebtoonScene(doc, { id: 'a', slices: [] });
	assert.deepEqual(doc.scenes[1], { id: 'story-a-2', canon: 'a', representations: [{ id: 'a', slices: [], kind: 'webtoon' }], picks: [{ by: 'webtoon', rep: 'a' }] });
	assert.equal(storySceneOf({ id: 'q' }).id, 'story-q');
});
