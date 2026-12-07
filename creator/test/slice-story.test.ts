import { test } from 'node:test';
import assert from 'node:assert/strict';
import { sliceStoryLink } from '../src/lib/editor/slice-story.ts';

const data = { scenes: [
	{ id: 'story-a', representations: [{ kind: 'webtoon', id: 'opening', slices: [{}] }] },
	{ id: 'story-b', representations: [{ kind: 'webtoon', id: 'ending', slices: [{ shot: 'sb-25-1' }] }] }
] };
const link = (query: string, chapter = data) => sliceStoryLink('catpope', 3, query, chapter);

test('slice and group doors open the authored Story scene, not a slice index', () => {
	assert.equal(link('?group=ending&slice=2'), 'scutoons-deck://story/chapter:catpope:3.story-b');
	assert.equal(link('?shot=sb-25-1'), 'scutoons-deck://story/chapter:catpope:3.story-b');
	assert.equal(link('?group=2'), 'scutoons-deck://story/chapter:catpope:3.story-b');
	assert.equal(link('?group=opening&slice=1'), 'scutoons-deck://story/chapter:catpope:3.story-a');
});
test('stale or incomplete editor links still open the chapter', () => {
	for (const query of ['?group=gone&slice=1', '?slice=3', '?shot=gone', '?section=slice', '?group=999']) {
		assert.equal(link(query), 'scutoons-deck://story/chapter:catpope:3');
	}
	assert.equal(link('?group=opening', { scenes: [] }), 'scutoons-deck://story/chapter:catpope:3');
});
test('chapter metadata, audio and ordinary links stay in the creator', () => {
	for (const query of ['', '?section=meta', '?section=audio', '?lang=de']) assert.equal(link(query), null);
});
