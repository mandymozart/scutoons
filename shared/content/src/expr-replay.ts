// expr-replay.ts (#1169, cut 9): the exprChecks→problems replay the core's validate_neutral leaves to its callers
// while expr/ is still TypeScript (the `exprChecks` worklist is the seam; it goes when the analyser is ported). The
// replayed diagnostics are merged back where the TS validateNeutral's collectors put them – same problems, same
// order – so every consumer on the core path reports exactly what the TS one did. Used by the migrated callers
// (check-draft, creator-cover-check, the MCP server); NOT re-exported by index.ts (the seam's callers import it
// directly until the flag day removes it).
import { analyseExpression, analyseText, type AnalyseOptions } from './expr/analyse.ts';
import type { NeutralLanguages, NeutralKind } from './neutral.ts';
import { forEachText } from './neutralize.ts';
import type { Path } from './paths.ts';
import { factNames } from './reach.ts';
import { exprLevel, type Problem } from './validate.ts';
import type { CoreValidateContext, NeutralValidation } from './core-getters.ts';

/** one exprChecks worklist entry (the core's Problem has no `code` field – `expr:<code>` is added here) */
export type ExprCheck = NeutralValidation['exprChecks'][number];

// validate.ts checkTextExpressions / checkCondition, run on the core's worklist
const exprAt = (p: { start: number; end: number; args?: string[]; suggestion?: string }, line?: number): Problem['expr'] => ({
	start: p.start,
	end: p.end,
	...(line !== undefined ? { line } : {}),
	...(p.args ? { args: p.args } : {}),
	...(p.suggestion ? { suggestion: p.suggestion } : {})
});
const at = (p: { start: number; end: number }) => `${p.start + 1}${p.end > p.start + 1 ? `–${p.end}` : ''}`;
function replayCheck(check: ExprCheck, ctx: CoreValidateContext, known: AnalyseOptions): Problem[] {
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

const samePath = (a: Path, b: Path) => a.length === b.length && a.every((s, i) => s === b[i]);
const startsWith = (path: Path, prefix: Path) => prefix.every((s, i) => path[i] === s);
// a loop-1 (per-locale shape) problem's message – vs the loop-2 translation comparisons on the same leaf/locale
const SHAPE = /^the \S+ \S+ must be |^release must be a date |^status must be published, draft or coming-soon /;
const SOURCE_MISSING = /\(the source language; readers get the \w+ text\)$/;

/**
 * The core's problems + the replayed expression diagnostics in validateNeutral's order: the locale-less block first
 * (condition diagnostics back where their event's other findings sit – after the last problem on the event's path),
 * then the per-locale tail rebuilt leaf by leaf like the TS collectors: per locale the shape problems and the
 * expression diagnostics, then the missing-source warning, then the translation comparisons.
 */
export function withExpressionDiagnostics(
	kind: string,
	doc: unknown,
	languages: NeutralLanguages,
	ctx: CoreValidateContext,
	core: Problem[],
	exprChecks: readonly ExprCheck[]
): Problem[] {
	const known: AnalyseOptions = {
		knownNames: ctx.facts ? factNames({ toon: ctx.facts.toon, variables: new Set(ctx.facts.variables) }) : undefined,
		knownItems: ctx.items
	};
	const boundary = core.findIndex((p) => p.locale !== null);
	const split = boundary === -1 ? core.length : boundary;
	const prefix = core.slice(0, split);
	const tail = core.slice(split);
	const byKey = new Map<string, Problem[]>();
	const key = (path: Path, locale: string | null) => `${JSON.stringify(path)}|${locale}`;
	for (const p of tail) {
		const k = key(p.path, p.locale);
		if (!byKey.has(k)) byKey.set(k, []);
		byKey.get(k)!.push(p);
	}
	const textChecks = new Map<string, ExprCheck[]>();
	const conditionChecks: ExprCheck[] = [];
	for (const check of exprChecks) {
		if (check.what === 'the condition') {
			conditionChecks.push(check);
			continue;
		}
		const k = key(check.path, check.what.split(' ')[1]);
		if (!textChecks.has(k)) textChecks.set(k, []);
		textChecks.get(k)!.push(check);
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
	const isObj = (v: unknown): v is Record<string, unknown> => !!v && typeof v === 'object' && !Array.isArray(v);
	const out = [...prefix];
	const take = (path: Path, locale: string | null, keep: (p: Problem) => boolean) => {
		const k = key(path, locale);
		const list = byKey.get(k) ?? [];
		const rest: Problem[] = [];
		for (const p of list) (keep(p) ? out : rest).push(p);
		byKey.set(k, rest);
	};
	forEachText(kind === 'index' ? 'toon' : (kind as NeutralKind), doc, (path, value) => {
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
