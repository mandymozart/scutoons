// the exprChecks replay seam (#1169, cuts 8–9): the core's validate_neutral problems + the exprChecks replayed through
// the TS analyser (shared/content/src/expr-replay.ts) must equal the full TS validateNeutral – same diagnostics, same
// order – on every shared vector.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { validateNeutral as tsValidateNeutral } from '../../shared/content/src/validate.ts';
import { validateNeutral as coreValidateNeutral } from '../../shared/content/src/core-getters.ts';
import { withExpressionDiagnostics } from '../../shared/content/src/expr-replay.ts';
import { loadContentCore } from '../../shared/live-deck/src/content-core.ts';
import { context } from '../gen-validate-vectors.ts';

const vectors = JSON.parse(readFileSync(new URL('../../server/schema/tables/validate.vectors.json', import.meta.url), 'utf8'));

await loadContentCore({
	glue: new URL('../../shared/live-deck/wasm/space_web.js', import.meta.url).href,
	bytes: readFileSync(new URL('../../shared/live-deck/wasm/space_web_bg.wasm', import.meta.url))
});

test('core problems + replayed exprChecks equal the TS validateNeutral, in order', () => {
	for (const c of vectors.neutral) {
		const { problems, exprChecks } = coreValidateNeutral(c.kind, c.doc, c.languages, c.ctx);
		const merged = withExpressionDiagnostics(c.kind, c.doc, c.languages, c.ctx, problems, exprChecks);
		const expected = tsValidateNeutral(c.kind, c.doc, c.languages, context(c.ctx));
		assert.deepEqual(merged, expected, c.name);
	}
});
