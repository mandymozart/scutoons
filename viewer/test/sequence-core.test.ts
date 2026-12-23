// The sequence core in the reader (src/lib/sequence-core.ts): it comes after the first screen and at idle, never before;
// a core that fails leaves the reader without it. The wasm test skips, saying so, when sequence-web isn't built
// (`npm run build:wasm -w shared/live-deck -- --sequence`).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { chapterSequence, loadSequenceCore, type SequenceModule } from '../src/lib/sequence-core.ts';
import { afterFirstSlices } from '../src/lib/reading/first-slices.ts';
import { followingChapter, nextAction } from '../src/lib/reading/next-action.ts';
import { JumpToTargetType } from '@scutoons/content';

const CHAPTER = {
	number: 3,
	language: 'de',
	title: 'Feilchen',
	scenes: [
		{
			id: 'story-1',
			title: 'EXT. WINTERLICHES BERGDORF - TAG',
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
		reveal_bindings: () => '[]',
		ChapterSequence: class {
			constructor(chapter: string) {
				const input = JSON.parse(chapter);
				assert.deepEqual(input.scenes[0].title, { de: CHAPTER.scenes[0].title });
				assert.deepEqual(input.scenes[0].representations, CHAPTER.scenes[0].representations);
				assert.deepEqual(input.scenes[0].picks, CHAPTER.scenes[0].picks);
				order.push(`built ${input.number}`);
			}
			sequence = () => '{"steps":[{"id":"a"},{"id":"b"},{"id":"c"}]}';
			step = () => 0;
			next = () => '{"to":"end","why":"sequenceEnd","auto":false}';
			window = (at: number, ahead: number, behind: number, held: Uint32Array) => {
				assert.deepEqual([at, ahead, behind, ...held], [1, 1, 0, 0]);
				return '{"prepare":[1,2],"keep":[],"release":[0],"away":"chapter:4"}';
			};
			free() {}
		},
		Lettering: class {
			set = () => 'null';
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
	assert.ok(seq);
	const window = seq.window(1, { ahead: 1, behind: 0 }, [0]);
	assert.deepEqual(window.prepare.map((step) => seq.label(step)), ['b', 'c']);
	assert.equal(window.away, 'chapter:4');
	seq.free();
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

test('leaving the chapter while its first screen loads skips the idle work and the module load', async () => {
	const lifetime = new AbortController();
	let finish!: () => void;
	const first = new Promise<void>((resolve) => (finish = resolve));
	const pending = chapterSequence(CHAPTER, {
		firstScreen: () => first,
		idle: () => assert.fail('idle work after leaving'),
		load: () => assert.fail('load after leaving'),
		signal: lifetime.signal
	});
	lifetime.abort();
	finish();
	assert.equal(await pending, null);
});

test('the first screen waits for a video poster to decode and paint', async (t) => {
	let decoded!: () => void;
	const decoding = new Promise<void>((resolve) => (decoded = resolve));
	class Poster {
		src = '';
		complete = true;
		decode() {
			assert.equal(this.src, '/poster.webp');
			return decoding;
		}
	}
	const frames: FrameRequestCallback[] = [];
	const mocks = {
		Image: Poster,
		HTMLImageElement: Poster,
		requestAnimationFrame: (fn: FrameRequestCallback) => frames.push(fn)
	};
	for (const [key, value] of Object.entries(mocks)) {
		const before = Object.getOwnPropertyDescriptor(globalThis, key);
		t.after(() => {
			if (before) Object.defineProperty(globalThis, key, before);
			else Reflect.deleteProperty(globalThis, key);
		});
		Object.defineProperty(globalThis, key, { configurable: true, value });
	}
	const node = {
		querySelectorAll: () => [{ querySelector: () => ({ poster: '/poster.webp', readyState: 0 }) }]
	} as unknown as HTMLElement;
	let ready = false;
	const waiting = afterFirstSlices(node).then(() => (ready = true));
	frames.shift()!(0);
	await new Promise((resolve) => setImmediate(resolve));
	assert.equal(ready, false);
	assert.equal(frames.length, 0);
	decoded();
	await new Promise((resolve) => setImmediate(resolve));
	assert.equal(ready, false);
	frames.shift()!(16);
	await waiting;
	assert.equal(ready, true);
});

test('chapter access and release are applied to the core destination, preserving season order', () => {
	const draft = { number: 5, status: 'draft' };
	const entries = [{ number: 3, status: 'published' }, draft, { number: 4, status: 'published' }];
	assert.equal(followingChapter(3, entries), draft);
	assert.equal(followingChapter(2, entries), entries[0]);
	const label = (at: number) => at === 1 ? 'scene-b' : undefined;
	const away = { to: { away: 'chapter:5' }, why: 'sequenceEnd', auto: false } as const;
	assert.deepEqual(nextAction(away, label, undefined, draft, undefined, true, false), { kind: 'coming-soon', chapter: 5 });
	assert.deepEqual(nextAction(away, label, undefined, draft, undefined, true, true), { kind: 'chapter', chapter: 5 });
	const published = { number: 5, status: 'published' };
	assert.deepEqual(nextAction(away, label, undefined, published, undefined, false, false), { kind: 'members', chapter: 5 });
	assert.deepEqual(nextAction(away, label, undefined, published, { number: 5, isPreview: true }, false, false), { kind: 'chapter', chapter: 5 });
	const soon = { number: 5, status: 'coming-soon' };
	assert.deepEqual(nextAction(away, label, undefined, soon, { number: 5, release: '2027-01-01' }, true, true), {
		kind: 'coming-soon', chapter: 5, release: '2027-01-01'
	});
	assert.deepEqual(nextAction({ ...away, to: 'end' }, label, undefined, draft, undefined, true, false), { kind: 'season-end' });
	assert.deepEqual(nextAction({ to: { step: 1 }, why: 'order', auto: false }, label, undefined, draft, undefined, true, false), {
		kind: 'group', label: 'scene-b'
	});
	const target = { type: JumpToTargetType.CHAPTER, value: '5', anyOf: ['scene-b', 'scene-c'] };
	assert.deepEqual(nextAction({ ...away, why: 'authored', auto: true }, label, target, draft, undefined, true, false), {
		kind: 'jump', target, auto: true
	});
});

const built = fileURLToPath(new URL('../static/live/sequence_web_bg.wasm', import.meta.url));
test('the real core walks the served chapter', { skip: existsSync(built) ? false : 'sequence-web is not built' }, async () => {
	const base = pathToFileURL(fileURLToPath(new URL('../static/live/', import.meta.url))).href;
	const core = await loadSequenceCore(base, readFileSync(built));
	const seq = await chapterSequence({ ...CHAPTER, nextChapter: 5 }, { firstScreen: async () => {}, idle: (fn) => fn(), load: async () => core });
	assert.ok(seq);
	assert.equal(seq.step('c'), 2);
	assert.equal(seq.label(2), 'c');
	assert.deepEqual(seq.next(), { to: { step: 0 }, why: 'order', auto: false });
	assert.deepEqual(seq.next(1), { to: { away: 'chapter:4' }, why: 'authored', auto: false });
	assert.deepEqual(seq.window(0, { ahead: 1, behind: 0 }), { prepare: [0, 1], keep: [], release: [], away: 'chapter:4' });
	assert.deepEqual(seq.next(2), { to: { away: 'chapter:5' }, why: 'sequenceEnd', auto: false });
	assert.deepEqual(seq.window(2, { ahead: 1, behind: 0 }), { prepare: [2], keep: [], release: [], away: 'chapter:5' });
	seq.free();
});


test('the real reveal operation resolves the exact placement and translated box across slices', { skip: !existsSync(built) }, async () => {
	const wasm = readFileSync(built);
	const module = await loadSequenceCore(new URL('../static/live/', import.meta.url).href, wasm);
	const event = { type: 'showTextBox', id: 'linked-reveal', params: { dialog: 'seam' } };
	const group = { slices: [
		{ width: 390, height: 500, items: [{ id: 'other', action: 'events', events: [] }, { id: 'linked', action: 'events', events: [event] }] },
		{ width: 390, height: 625, dialog: [{ id: 'seam', text: { de: 'Ein Schritt.', en: 'One step.' } }] }
	] };
	const json = JSON.stringify(group);
	const expected = [{ placement: 'linked', event: 'linked-reveal', boxId: 'seam' }];
	assert.deepEqual(JSON.parse(module.reveal_bindings(json)), expected);
	assert.deepEqual(JSON.parse(module.reveal_bindings(json, JSON.stringify(event), 'other')), []);
	assert.deepEqual(JSON.parse(module.reveal_bindings(json, JSON.stringify(event), 'linked')), expected);
});
