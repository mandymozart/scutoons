// The chapter reachability cases every language runs (server/schema/tables/reach.vectors.json), run here against the
// real TS functions – the same cases deck-story's `reach` tests run on the Rust port (#1169). `{"undefined": true}`
// marks an absent (JS undefined) input; `facts` carries the ToonFacts' Sets as lists.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { variableKey, writtenVariable } from '../src/variables.ts';
import {
	toonFacts,
	factKey,
	factNames,
	similarVariable,
	askVariable,
	isConditional,
	triggerKey,
	runRepeat,
	neverTrue,
	chapterReach,
	type ToonFacts
} from '../src/reach.ts';

const v = JSON.parse(readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), '../../../server/schema/tables/reach.vectors.json'), 'utf8'));
const input = (c: { value?: unknown; undefined?: boolean }) => (c.undefined ? undefined : c.value);
const facts = (f: any): ToonFacts | undefined =>
	f == null ? undefined : { ...(f.toon !== undefined ? { toon: f.toon } : {}), variables: new Set(f.variables), labels: new Set(f.labels), ...(f.reads !== undefined ? { reads: new Set(f.reads) } : {}) };
const factsJson = (f: ToonFacts) => ({
	...(f.toon !== undefined ? { toon: f.toon } : {}),
	variables: [...f.variables],
	...(f.reads !== undefined ? { reads: [...f.reads] } : {}),
	labels: [...f.labels]
});

test('variableKey / writtenVariable', () => {
	for (const c of v.variableKey) assert.equal(variableKey(c.written, c.toon), c.expect, JSON.stringify(c));
	for (const c of v.writtenVariable) assert.equal(writtenVariable(c.key, c.toon), c.expect, JSON.stringify(c));
});
test('toonFacts', () => {
	for (const c of v.toonFacts) {
		const got = toonFacts(c.docs, { toon: c.toon, incoming: c.incoming, elsewhere: c.elsewhereSets || c.elsewhereReads ? { sets: c.elsewhereSets, reads: c.elsewhereReads } : undefined });
		assert.deepEqual(factsJson(got), c.expect, JSON.stringify(c));
	}
});
test('factKey / factNames', () => {
	for (const c of v.factKey) assert.equal(factKey(c.toon === undefined ? undefined : { toon: c.toon }, c.written), c.expect, JSON.stringify(c));
	for (const c of v.factNames) assert.deepEqual(factNames({ toon: c.toon }, c.keys), c.expect, JSON.stringify(c));
});
test('similarVariable', () => {
	for (const c of v.similarVariable) assert.equal(similarVariable(c.name, c.known), c.expect ?? undefined, JSON.stringify(c));
});
test('askVariable / isConditional', () => {
	for (const c of v.askVariable) assert.equal(askVariable(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.isConditional) assert.equal(isConditional(input(c)), c.expect, JSON.stringify(c));
});
test('triggerKey / runRepeat', () => {
	for (const c of v.triggerKey) assert.equal(triggerKey(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.runRepeat) assert.deepEqual(runRepeat(input(c)), c.expect, JSON.stringify(c));
});
test('neverTrue', () => {
	for (const c of v.neverTrue) assert.equal(neverTrue(c.condition, facts(c.facts)), c.expect, JSON.stringify(c));
});
test('chapterReach', () => {
	for (const c of v.chapterReach) assert.deepEqual(chapterReach(c.groups, facts(c.facts)), c.expect, JSON.stringify(c));
});
