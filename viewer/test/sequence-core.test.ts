// The sequence core in the reader (src/lib/sequence-core.ts): it comes after the first screen and at idle, never before;
// a core that fails leaves the reader without it. The wasm test skips, saying so, when sequence-web isn't built
// (`npm run build:wasm -w shared/live-deck -- --sequence`).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { chapterSequence, loadSequenceCore, type SequenceModule } from '../src/lib/sequence-core.ts';

const CHAPTER = {
	number: 3,
	title: 'Feilchen',
	scenes: [
		{
			id: 'story-1',
			representations: [
				{ kind: 'webtoon', id: 'a', continues: true, slices: [] },
				{ kind: 'webtoon', id: 'b', slices: [], end: { target: { type: 'chapter', value: 4 } } }
			],
			picks: [
				{ by: 'webtoon', rep: 'a' },
				{ by: 'webtoon', rep: 'b' }
			]
		},
		{ id: 'story-2', representations: [{ kind: 'webtoon', id: 'c', slices: [] }], picks: [{ by: 'webtoon', rep: 'c' }] }
	]
};

test('the core is asked for only after the first screen and at idle', async () => {
	const order: string[] = [];
	let release!: () => void;
	const first = new Promise<void>((r) => (release = r));
	const fake: SequenceModule = {
		ChapterSequence: class {
			constructor(chapter: string) {
				order.push(`built ${JSON.parse(chapter).number}`);
			}
			sequence = () => '{}';
			step = () => 0;
			next = () => '{"to":"end","why":"sequenceEnd","auto":false}';
			window = () => '{"prepare":[],"keep":[],"release":[],"away":null}';
			free() {}
		}
	};
	const pending = chapterSequence(CHAPTER, {
		firstScreen: () => first.then(() => void order.push('first screen')),
		idle: (fn) => (order.push('idle'), fn()),
		load: async () => (order.push('load'), fake)
	});
	await new Promise((r) => setTimeout(r, 10));
	assert.deepEqual(order, [], 'nothing before the first screen');
	release();
	const seq = await pending;
	assert.deepEqual(order, ['first screen', 'idle', 'load', 'built 3']);
	assert.deepEqual(seq?.next(2), { to: 'end', why: 'sequenceEnd', auto: false });
});

test('a core that does not load leaves the reader without it', async () => {
	const warn = console.warn;
	console.warn = () => {};
	try {
		const seq = await chapterSequence(CHAPTER, { firstScreen: async () => {}, idle: (fn) => fn(), load: () => Promise.reject(new Error('404')) });
		assert.equal(seq, null);
	} finally {
		console.warn = warn;
	}
});

const built = fileURLToPath(new URL('../static/live/sequence_web_bg.wasm', import.meta.url));
test('the real core walks the served chapter', { skip: existsSync(built) ? false : 'sequence-web is not built' }, async () => {
	const base = pathToFileURL(fileURLToPath(new URL('../static/live/', import.meta.url))).href;
	const core = await loadSequenceCore(base, readFileSync(built));
	const seq = await chapterSequence(CHAPTER, { firstScreen: async () => {}, idle: (fn) => fn(), load: async () => core });
	assert.ok(seq);
	assert.equal(seq.step('c'), 2);
	assert.deepEqual(seq.next(), { to: { step: 0 }, why: 'order', auto: false });
	assert.deepEqual(seq.next(1), { to: { away: 'chapter:4' }, why: 'authored', auto: false });
	assert.deepEqual(seq.window(0, { ahead: 1, behind: 0 }), { prepare: [0, 1], keep: [], release: [], away: 'chapter:4' });
	seq.free();
});
