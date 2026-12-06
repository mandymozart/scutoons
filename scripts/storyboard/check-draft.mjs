// The creator's own checks on a compiled chapter draft – what save_draft would run, now on the content core (#1169,
// cut 8): structural and locale-map problems come from the space-web wasm's validate_neutral. The expression
// diagnostics are replayed through the still-TS analyser (analyseText / analyseExpression) from the core's
// `exprChecks` worklist – the seam until expr/ is ported – and merged back where validateNeutral's TS body put them.
//   node --experimental-transform-types --no-warnings scripts/storyboard/check-draft.mjs storyboards/_out/s1c3/chapter.draft.json [chapter:catpope:3]
// Missing translations are counted, not listed (they come with the translation step).

import { readFileSync } from 'node:fs';
import { analyseExpression, analyseText, exprLevel, factNames, forEachText } from '../../shared/content/src/index.ts';
import { validateNeutral } from '../../shared/content/src/core-getters.ts';
import { loadContentCore } from '../../shared/live-deck/src/content-core.ts';
import { fileURLToPath } from 'node:url';

// validate.ts checkTextExpressions / checkCondition, run on the core's worklist (its Problem has no `code` field –
// `expr:<code>` is added here exactly as the TS collector did).
const exprAt = (p, line) => ({
	start: p.start,
	end: p.end,
	...(line !== undefined ? { line } : {}),
	...(p.args ? { args: p.args } : {}),
	...(p.suggestion ? { suggestion: p.suggestion } : {})
});
const at = (p) => `${p.start + 1}${p.end > p.start + 1 ? `–${p.end}` : ''}`;
function replayCheck(check, ctx, known) {
	if (check.what === 'the condition') {
		return analyseExpression(check.text, known).errors.map((p) => ({
			level: exprLevel(p),
			file: ctx.file,
			locale: null,
			path: check.path,
			message: `the condition: ${p.message} – at ${at(p)}`,
			code: `expr:${p.code}`,
			expr: exprAt(p)
		}));
	}
	const locale = check.what.split(' ')[1]; // `the {locale} {word}…`
	return analyseText(check.text, known).errors.map((p) => {
		const message =
			p.code === 'old-clock-syntax'
				? `\`{${p.args?.[0]}:clock}\` is the old clock form – write \`{clock(${p.args?.[0]})}\` (stored texts: run the migration 2026-10-06-clock-syntax)`
				: p.message;
		const snippet = check.text.slice(p.start, Math.min(p.end, p.start + 40)) || check.text.slice(Math.max(0, p.start - 10), p.start + 10);
		return {
			level: exprLevel(p),
			file: ctx.file,
			locale,
			path: check.path,
			message: `${check.what}: ${message} – at ${at(p)} \`${snippet}\``,
			code: `expr:${p.code}`,
			expr: exprAt(p, check.line)
		};
	});
}

const samePath = (a, b) => a.length === b.length && a.every((s, i) => s === b[i]);
const startsWith = (path, prefix) => prefix.every((s, i) => path[i] === s);
// a loop-1 (per-locale shape) problem's message – vs the loop-2 translation comparisons on the same leaf/locale
const SHAPE = /^the \S+ \S+ must be |^release must be a date |^status must be published, draft or coming-soon /;
const SOURCE_MISSING = /\(the source language; readers get the \w+ text\)$/;

/**
 * The core's problems + the replayed expression diagnostics in validateNeutral's order: the locale-less block first
 * (condition diagnostics back where their event's other findings sit – after the last problem on the event's path),
 * then the per-locale tail rebuilt leaf by leaf like the TS collectors: per locale the shape problems and the
 * expression diagnostics, then the missing-source warning, then the translation comparisons.
 */
export function withExpressionDiagnostics(kind, doc, languages, ctx, core, exprChecks) {
	const known = { knownNames: ctx.facts ? factNames(ctx.facts) : undefined, knownItems: ctx.items };
	const boundary = core.findIndex((p) => p.locale !== null);
	const split = boundary === -1 ? core.length : boundary;
	const prefix = core.slice(0, split);
	const tail = core.slice(split);
	const byKey = new Map();
	const key = (path, locale) => `${JSON.stringify(path)}|${locale}`;
	for (const p of tail) {
		const k = key(p.path, p.locale);
		if (!byKey.has(k)) byKey.set(k, []);
		byKey.get(k).push(p);
	}
	const textChecks = new Map();
	const conditionChecks = [];
	for (const check of exprChecks) {
		if (check.what === 'the condition') {
			conditionChecks.push(check);
			continue;
		}
		const k = key(check.path, check.what.split(' ')[1]);
		if (!textChecks.has(k)) textChecks.set(k, []);
		textChecks.get(k).push(check);
	}

	for (const check of conditionChecks) {
		const problems = replayCheck(check, ctx, known);
		const eventPath = check.path.slice(0, -2); // […, 'events', i, 'if', 'expr'] → the event
		// where the TS traversal reported it: after the event's deeper findings, before the ones on the event itself
		let at = prefix.length;
		let before = prefix.length;
		for (let i = 0; i < prefix.length; i++) {
			if (startsWith(prefix[i].path, eventPath) && prefix[i].path.length > eventPath.length) at = i + 1;
			else if (samePath(prefix[i].path, eventPath)) {
				before = i;
				break;
			}
		}
		prefix.splice(Math.min(at, before), 0, ...problems);
	}

	const all = [...new Set([languages.source, ...(languages.languages ?? [])])];
	const isObj = (v) => !!v && typeof v === 'object' && !Array.isArray(v);
	const out = [...prefix];
	const take = (path, locale, keep) => {
		const k = key(path, locale);
		const list = byKey.get(k) ?? [];
		const rest = [];
		for (const p of list) (keep(p) ? out : rest).push(p);
		byKey.set(k, rest);
	};
	forEachText(kind === 'index' ? 'toon' : kind, doc, (path, value) => {
		if (!isObj(value)) return;
		for (const locale of Object.keys(value)) {
			take(path, locale, (p) => SHAPE.test(p.message));
			for (const check of textChecks.get(key(path, locale)) ?? []) out.push(...replayCheck(check, ctx, known));
		}
		take(path, languages.source, (p) => SOURCE_MISSING.test(p.message));
		for (const locale of all) if (locale !== languages.source) take(path, locale, () => true);
	});
	for (const rest of byKey.values()) out.push(...rest); // safety: anything the leaf walk did not place
	return out;
}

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
