// The Filmstrip (src/lib/editor/filmstrip.ts).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { frameWidth, groupOpen, sliceAt, sliceId, sliceStrip, type FilmGroup } from '../src/lib/editor/filmstrip.ts';

test('a frame keeps its own shape between a sliver and a wide band', () => {
	assert.equal(frameWidth(9 / 16, 3), 3 * (9 / 16));
	assert.equal(frameWidth(1 / 5, 3), 3 * 0.3);
	assert.equal(frameWidth(3, 3), 3 * 2.2);
	assert.equal(frameWidth(Number.NaN, 2), 2);
	assert.equal(frameWidth(0, 2), 2);
});

test('a group is open while it holds the current part, or as the member left it', () => {
	const g: FilmGroup = { key: 'a', label: 'A', frames: [{ id: 'x', label: 'x', aspect: 1 }] };
	assert.equal(groupOpen(g, 'x', {}), true);
	assert.equal(groupOpen(g, 'y', {}), false);
	assert.equal(groupOpen(g, 'x', { a: false }), false);
	assert.equal(groupOpen(g, 'y', { a: true }), true);
});

test("a chapter's slices as the filmstrip: a group per slice group, a frame per slice in its picture's shape", () => {
	const strip = sliceStrip([{ slices: [{ image: 'c3/1.webp', width: 390, height: 1248, shot: 'sb-25-1' }, null, {}] }, {}], (g) => `G${g}`, (p) => `cdn/${p}`);
	assert.deepEqual(strip.map((g) => [g.key, g.label, g.frames.length]), [['group-0', 'G0', 3], ['group-1', 'G1', 0]]);
	assert.deepEqual(strip[0].frames[0], { id: '0/0', label: '1', detail: 'sb-25-1', aspect: 390 / 1248, src: 'cdn/c3/1.webp' });
	assert.equal(strip[0].frames[1].aspect, 390 / 624);
	assert.equal(strip[0].frames[2].src, null);
	assert.deepEqual(sliceAt(sliceId(2, 7)), { group: 2, slice: 7 });
	assert.equal(sliceAt('sb-25-1'), null);
});
