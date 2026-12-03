// Renaming a webtoon scene's id along (lib/editor/group-rename.ts): the dry run lists every reference, the other
// chapters that refer to it are the saves, the open chapter changes only when applied; a clash is refused.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { webtoonScenes } from '@scutoons/content';
import { applyGroupRename, groupRenameProblem, planGroupRename } from '../src/lib/editor/group-rename.ts';
import { storyOf } from './story-of.ts';

const jump = (value: string, label: string) => ({ type: 'jumpTo', params: { target: { type: 'chapter', value, label } } });
const scenesOf = (doc: unknown) => webtoonScenes<any>(doc as { scenes?: unknown[] });

test('a rename along: the list, the saves, the open chapter', () => {
	const current = { scenes: storyOf([{ id: 'start', events: [jump('2', 'forest')] }, { id: 'forest', slices: [] }]) };
	const others = [
		{ key: 'chapter:catpope:1', number: 1, content: { scenes: storyOf([{ id: 'a', end: { target: { type: 'chapter', value: '2', label: 'forest' } } }]) }, base: 41 },
		{ key: 'chapter:catpope:3', number: 3, content: { scenes: storyOf([{ id: 'forest', events: [jump('3', 'forest')] }]) }, base: 7 }
	];
	const input = { toon: 'catpope', chapter: 2, from: 'forest', to: 'woods', current, others };
	const plan = planGroupRename(input);
	assert.deepEqual(plan.lines, ['Chapter 2 · webtoon scene 1 (start) · event 1 · jump target', 'Chapter 1 · webtoon scene 1 (a) · end · jump target']);
	assert.deepEqual(plan.saves, [
		{ key: 'chapter:catpope:1', content: { scenes: storyOf([{ id: 'a', end: { target: { type: 'chapter', value: '2', label: 'woods' } } }]) }, base: 41 }
	]);
	assert.equal(scenesOf(current)[1].id, 'forest', 'the dry run leaves the open chapter');
	assert.equal(scenesOf(others[0].content)[0].end.target.label, 'forest', 'and the loaded ones');
	applyGroupRename(current, input);
	assert.equal(scenesOf(current)[1].id, 'woods');
	assert.equal(scenesOf(current)[0].events[0].params.target.label, 'woods');
	assert.deepEqual([current.scenes[1].canon, current.scenes[1].picks[0].rep], ['woods', 'woods'], 'its story scene names it along');
});

test('a clash or a bad id is refused', () => {
	const groups = [{ id: 'start' }, { id: 'forest' }];
	assert.match(groupRenameProblem(groups, 'forest', 'start') ?? '', /already called "start"/);
	assert.match(groupRenameProblem(groups, 'forest', 'two words') ?? '', /isn't a valid id/);
	assert.equal(groupRenameProblem(groups, 'forest', 'woods'), null);
	assert.match(groupRenameProblem(groups, 'nope', 'woods') ?? '', /no webtoon scene "nope"/);
	assert.throws(() => planGroupRename({ toon: 't', chapter: 1, from: 'forest', to: 'start', current: { scenes: storyOf(groups) }, others: [] }), /already called/);
});
