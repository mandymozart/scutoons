// The real core's complete diagnostics must equal the TS validator in the same order.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { validateNeutral as tsValidateNeutral, type Problem } from '@scutoons/content';
import { context } from '../../../scripts/gen-validate-vectors.ts';
import { bootContentCore, coreDir } from '../src/core-history.ts';
import { neutralProblems } from '../src/server.ts';

const wasm = coreDir() !== null;
if (wasm) await bootContentCore();

const vectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/validate.vectors.json', import.meta.url), 'utf8'));

test('neutralProblems: complete core output equals TS validateNeutral on every shared vector', { skip: !wasm && 'core wasm not built' }, () => {
	for (const c of vectors.neutral) {
		assert.deepEqual(neutralProblems(c.kind, c.doc, c.languages, c.ctx), tsValidateNeutral(c.kind, c.doc, c.languages, context(c.ctx)) as Problem[], c.name);
	}
});
