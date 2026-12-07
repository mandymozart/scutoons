// The core returns complete ordered diagnostics without a TypeScript replay.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { validateNeutral as coreValidateNeutral } from '../../shared/content/src/core-getters.ts';
import { loadContentCore } from '../../shared/live-deck/src/content-core.ts';


const vectors = JSON.parse(readFileSync(new URL('../../server/schema/tables/validate.vectors.json', import.meta.url), 'utf8'));

await loadContentCore({
	glue: new URL('../../shared/live-deck/wasm/space_web.js', import.meta.url).href,
	bytes: readFileSync(new URL('../../shared/live-deck/wasm/space_web_bg.wasm', import.meta.url))
});

test('core problems equal the frozen TS vectors, in order and byte for byte (#1169: the TS twin is deleted)', () => {
	for (const c of vectors.neutral) {
		const result = coreValidateNeutral(c.kind, c.doc, c.languages, c.ctx);
		assert.deepEqual(Object.keys(result), ['problems'], c.name);
		assert.deepEqual(result.problems, c.expect.problems, c.name);
		assert.equal(JSON.stringify(result.problems), JSON.stringify(c.expect.problems), c.name);
	}
});
