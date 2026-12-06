// The core returns complete ordered diagnostics without a TypeScript replay.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { validateNeutral as tsValidateNeutral } from '../../shared/content/src/validate.ts';
import { validateNeutral as coreValidateNeutral } from '../../shared/content/src/core-getters.ts';
import { loadContentCore } from '../../shared/live-deck/src/content-core.ts';
import { context } from '../gen-validate-vectors.ts';

const vectors = JSON.parse(readFileSync(new URL('../../server/schema/tables/validate.vectors.json', import.meta.url), 'utf8'));

await loadContentCore({
	glue: new URL('../../shared/live-deck/wasm/space_web.js', import.meta.url).href,
	bytes: readFileSync(new URL('../../shared/live-deck/wasm/space_web_bg.wasm', import.meta.url))
});

test('core problems equal the full TS validateNeutral, in order and byte for byte', () => {
	for (const c of vectors.neutral) {
		const result = coreValidateNeutral(c.kind, c.doc, c.languages, c.ctx);
		assert.deepEqual(Object.keys(result), ['problems'], c.name);
		const expected = tsValidateNeutral(c.kind, c.doc, c.languages, context(c.ctx));
		assert.deepEqual(result.problems, expected, c.name);
		assert.equal(JSON.stringify(result.problems), JSON.stringify(expected), c.name);
	}
});
