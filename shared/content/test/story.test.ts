// The shared story vectors (server/tests/fixtures/story/story.json) read as the generated types: the core's checks are
// not repeated here, only that the TypeScript side parses the same documents and the core's words travel with them.
import './load-core.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import type { Look, Representation, StoryChapter, StoryScene } from '../src/story.ts';
import { sliceImage, webtoonScenes, type WebtoonScene } from '../src/index.ts';

type Case = { name: string; chapter: StoryChapter | { groups: unknown[] }; problems: string[] };

const read = (url: string) => JSON.parse(readFileSync(new URL(url, import.meta.url), 'utf8'));
const { cases } = read('../../../server/tests/fixtures/story/story.json') as { cases: Case[] };
const schema = read('../schema/story.schema.json');

const defs = schema.definitions as Record<string, { oneOf?: { properties: { kind: { const: string } } }[]; anyOf?: { pattern?: string }[]; enum?: string[] }>;
const kinds = new Set(defs.Representation.oneOf!.map((v) => v.properties.kind.const));
const looks = new Set(defs.SceneLook.enum);
// a Library look: its canvas's address, as the schema's pattern reads it
const libraryLook = new RegExp(defs.Look.anyOf!.find((v) => v.pattern)!.pattern!);
const isLook = (look: Look) => looks.has(look) || libraryLook.test(look);

const scenesOf = (c: Case): StoryScene[] => ('scenes' in c.chapter ? c.chapter.scenes : []);

test('the valid vectors parse as StoryChapter: every kind and look is one the schema names', () => {
	const valid = cases.filter((c) => c.problems.length === 0);
	assert.ok(valid.some((c) => scenesOf(c).length > 0), 'a valid story with scenes');
	assert.ok(valid.some((c) => scenesOf(c).some((s) => s.picks?.some((p) => p.look && libraryLook.test(p.look)))), 'a pick in a Library look');
	for (const c of valid) {
		for (const scene of scenesOf(c)) {
			const reps: Representation[] = scene.representations;
			for (const r of reps) assert.ok(kinds.has(r.kind), `${c.name}: ${r.kind}`);
			assert.ok(reps.some((r) => r.id === scene.canon), `${c.name}: ${scene.id} canon`);
			for (const p of scene.picks ?? []) if (p.look) assert.ok(isLook(p.look), `${c.name}: ${p.look}`);
		}
	}
});

test('a webtoon scene keeps its group fields beside the story fields', () => {
	const scene = scenesOf(cases[0]).find((s) => s.id === 'story-25')!;
	const webtoon = scene.representations.find((r) => r.kind === 'webtoon')!;
	assert.equal(webtoon.id, 'scene-25');
	assert.deepEqual(webtoon.renderer, { type: 'vertical' });
	assert.equal(webtoon.based?.follow?.keys, 'ask');
});

test('a made video carries separate made-from and reviewed-up-to versions', () => {
	const c = cases.find((c) => c.name.startsWith('a video with a known run'))!;
	const video = scenesOf(c)[0].representations.find((r) => r.id === 'render');
	assert.ok(video?.kind === 'video');
	assert.equal(video.based?.seen, 6);
	assert.equal(video.based?.made_by?.from, 4);
	assert.equal(video.based?.made_by?.canvas, 'generator:scene-to-video');
	assert.equal(video.based?.made_by?.take, undefined);
	assert.deepEqual(schema.definitions.MadeBy.required, ['canvas', 'version', 'run', 'from']);
});

test('every refused vector carries the core\'s words', () => {
	const refused = cases.filter((c) => c.problems.length > 0);
	assert.ok(refused.length >= 8);
	for (const c of refused) for (const p of c.problems) assert.ok(p.length > 10 && !p.includes('PENDING'), `${c.name}: ${p}`);
	const said = refused.flatMap((c) => c.problems).join('\n');
	for (const words of ['exactly one canon mark', 'holds no such representation', 'runs in a loop']) assert.ok(said.includes(words), words);
});

// #1111 unit 5: the reader confirms it needs no `from`. The server resolves a from-slice when it serves the
// chapter (unit 3, `StoryScenes::forReader`, pinned to these same vectors' `fromPictures`); the reader reads the
// concrete picture through its own `sliceImage`. A slice whose `from` names nothing with a file to serve is
// served as stored: its `from` rides along inert, the reader reads its own picture (none = an empty box).
test('a from-slice is served resolved: the reader reads the concrete picture, never `from`', () => {
	const withPictures = cases.filter((c): c is Case & { fromPictures: Record<string, (string | null)[]> } => 'fromPictures' in c);
	assert.ok(withPictures.length > 0, 'a vector case with fromPictures');
	for (const c of withPictures) {
		for (const [id, pictures] of Object.entries(c.fromPictures)) {
			const webtoon = webtoonScenes<WebtoonScene>(c.chapter).find((s) => s.id === id);
			assert.ok(webtoon, `${c.name}: the served webtoon scene ${id}`);
			pictures.forEach((picture, i) => {
				const stored = webtoon.slices?.[i] as unknown as Record<string, unknown> | undefined;
				assert.ok(stored, `${c.name}: slice ${i + 1} of ${id}`);
				// what the server hands the reader (the vector's expectation): a concrete file replaces `from`
				// and the replaced own picture's variants; nothing to serve → the slice as stored
				const served: Record<string, unknown> = picture === null ? { ...stored } : { ...stored, image: picture };
				if (picture === null) {
					// nothing to serve → as stored: the reader reads the slice's own picture (none = an empty box);
					// an inert `from` never becomes a picture
					const own = typeof stored.image === 'string' ? stored.image : undefined;
					assert.equal(sliceImage(served, i)?.path ?? undefined, own, `${c.name}: the reader reads the slice's own picture, never its from`);
				} else {
					delete served.from;
					delete served.imageVariants;
					assert.equal(sliceImage(served, i)?.path, picture, `${c.name}: the reader reads the concrete picture, no from`);
				}
			});
		}
	}
});
