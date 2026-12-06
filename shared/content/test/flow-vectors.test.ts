// The chapter story-flow cases every language runs (server/schema/tables/flow.vectors.json), run here against the
// real TS `chapterFlow` – the same cases deck-story's `flow` tests run on the Rust port (#1169 C10). The options'
// `facts` / `reach` carry the ToonFacts' Sets and the ChapterReach as plain data (the wasm getter's wire form); the
// `name` / `text` callbacks are dropped in the port – no case uses them.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { chapterFlow, groupFlow, sliceFlow, toonFlow, universeFlow, type FlowOptions } from '../src/flow.ts';
import type { ToonFacts } from '../src/reach.ts';

const v = JSON.parse(readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), '../../../server/schema/tables/flow.vectors.json'), 'utf8'));
const facts = (f: any): ToonFacts | undefined =>
	f == null ? undefined : { ...(f.toon !== undefined ? { toon: f.toon } : {}), variables: new Set(f.variables), labels: new Set(f.labels), ...(f.reads !== undefined ? { reads: new Set(f.reads) } : {}) };

for (const kind of ['groupFlow', 'sliceFlow', 'toonFlow', 'universeFlow']) test(`${kind} vectors`, () => {
    for (const c of v[kind]) {
        const options = { ...c.options, ...(c.options?.facts ? { facts: facts(c.options.facts) } : {}) };
        const got = kind === 'groupFlow' ? groupFlow(c.groups, c.group, options) : kind === 'sliceFlow' ? sliceFlow(c.groups, c.group, c.slice, options) : kind === 'toonFlow' ? (() => { const result = toonFlow(c.input, options); return { ...result, reach: [...result.reach] }; })() : universeFlow(c.input);
        assert.deepEqual(JSON.parse(JSON.stringify(got)), c.expect, c.name);
    }
});

test('chapterFlow vectors (server/schema/tables/flow.vectors.json)', () => {
	for (const c of v.chapterFlow) {
		const options: FlowOptions = {
			...(c.options?.chapter !== undefined ? { chapter: c.options.chapter } : {}),
			...(c.options?.toon !== undefined ? { toon: c.options.toon } : {}),
			...(c.options?.facts ? { facts: facts(c.options.facts) } : {}),
			...(c.options?.reach ? { reach: c.options.reach } : {}),
			...(c.options?.nextChapter !== undefined ? { nextChapter: c.options.nextChapter } : {})
		};
		assert.deepEqual(JSON.parse(JSON.stringify(chapterFlow(c.groups, options))), c.expect, c.name ?? JSON.stringify(c.groups));
	}
});
