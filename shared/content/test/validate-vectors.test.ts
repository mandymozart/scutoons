import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { expected, context } from '../../../scripts/gen-validate-vectors.ts';
import { validateFile, validateLocales, sceneCastSuggestions } from '../src/validate.ts';

import { validateNeutral as coreValidateNeutral } from '../src/core-getters.ts';
import { installCore, uninstallCore, type ContentCoreExports } from '../src/core.ts';

const vectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/validate.vectors.json', import.meta.url), 'utf8'));
test('shared validateNeutral vectors are real TS output, with only the approved expr seam deferred', () => {
	for (const c of vectors.neutral) assert.deepEqual(expected(c.kind, c.doc, c.languages, c.ctx), c.expect, c.name);
});
test('core validation adapter delegates without fallback and preserves missing versus null context', () => {
	uninstallCore();
	assert.throws(() => coreValidateNeutral('chapter', {}, { source: 'de', languages: [] }, { file: 'c' }), /content core/);
	const calls: unknown[][] = [];
	const response = { problems: [], exprChecks: [{ path: ['x'], text: '{coins}', what: 'the de text' }] };
	installCore(new Proxy({}, { get: (_target, name) => name === 'validate_neutral' ? (...args: string[]) => { calls.push(args.map((v, i) => i ? JSON.parse(v) : v)); return JSON.stringify(response); } : () => {} }) as ContentCoreExports);
	try {
		for (const ctx of [{ file: 'c' }, { file: 'c', seasonStatus: null }]) assert.deepEqual(coreValidateNeutral('chapter', null, { source: 'de', languages: [] }, ctx), response);
		assert.equal(Object.hasOwn(calls[0][3] as object, 'seasonStatus'), false);
		assert.deepEqual(calls[1][3], { file: 'c', seasonStatus: null });
	} finally { uninstallCore(); }
});

test('shared validateFile, validateLocales and sceneCastSuggestions vectors', () => {
	for (const c of vectors.file) assert.deepEqual(validateFile(c.kind, c.doc, c.locale, context(c.ctx)), c.expect);
	for (const c of vectors.locales) assert.deepEqual(validateLocales(c.kind, c.file, c.files, c.primary), c.expect);
	for (const c of vectors.sceneCast) assert.deepEqual(sceneCastSuggestions(c.scene, c.cast, c.file), c.expect);
});
