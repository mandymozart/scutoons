// The creator's own checks on a compiled chapter draft – what save_draft would run, on the content core (#1169, cuts
// 8–9): structural and locale-map problems come from the space-web wasm's validate_neutral. The expression
// diagnostics are replayed through the still-TS analyser from the core's `exprChecks` worklist – the seam until
// expr/ is ported – by shared/content/src/expr-replay.ts, merged back where validateNeutral's TS body put them.
//   node --experimental-transform-types --no-warnings scripts/storyboard/check-draft.mjs storyboards/_out/s1c3/chapter.draft.json [chapter:catpope:3]
// Missing translations are counted, not listed (they come with the translation step).

import { readFileSync } from 'node:fs';
import { validateNeutral } from '../../shared/content/src/core-getters.ts';
import { withExpressionDiagnostics } from '../../shared/content/src/expr-replay.ts';
import { loadContentCore } from '../../shared/live-deck/src/content-core.ts';
import { fileURLToPath } from 'node:url';

if (process.argv[1] === fileURLToPath(import.meta.url)) {
	await loadContentCore({
		glue: new URL('../../shared/live-deck/wasm/space_web.js', import.meta.url).href,
		bytes: readFileSync(new URL('../../shared/live-deck/wasm/space_web_bg.wasm', import.meta.url))
	});

	const [file, key = 'chapter'] = process.argv.slice(2);
	const doc = JSON.parse(readFileSync(file, 'utf8'));
	const languages = { source: 'de', languages: ['de', 'en'] };
	const ctx = { file: key };
	const { problems: coreProblems, exprChecks } = validateNeutral('chapter', doc, languages, ctx);
	const problems = withExpressionDiagnostics('chapter', doc, languages, ctx, coreProblems, exprChecks);
	const missing = problems.filter((p) => /^missing \w+ text/.test(p.message));
	const rest = problems.filter((p) => !missing.includes(p));
	for (const p of rest) console.log(`${p.level.padEnd(7)} ${p.locale ?? ''} ${p.path.join('.')} – ${p.message}`);
	console.log(`\n${rest.filter((p) => p.level === 'error').length} errors · ${rest.filter((p) => p.level === 'warning').length} warnings · ${missing.length} missing translations`);
	process.exit(rest.some((p) => p.level === 'error') ? 1 : 0);
}
