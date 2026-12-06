// The expr cases every language runs (server/schema/tables/expr.vectors.json), run here against the real TS
// functions – the same cases deck-story's `expr` tests run on the Rust port (#1169). `missing: true` marks an
// absent (JS undefined) result.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { analyseText, analyseExpression, didYouMean, editDistance, exprMessage } from '../src/expr/analyse.ts';
import { parseExpression, parseText } from '../src/expr/parse.ts';
import { evaluateExpression, evaluateText, showValue, type ExprResolver, type ExprValue } from '../src/expr/evaluate.ts';
import { EXPR_FUNCTIONS, EXPR_IMPLS, EXPR_NAMESPACES, type ExprImplContext } from '../src/expr/registry.ts';

const v = JSON.parse(readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), '../../../server/schema/tables/expr.vectors.json'), 'utf8'));

const hash = (text: string): number => {
	let h = 0x811c9dc5;
	for (let i = 0; i < text.length; i++) h = Math.imul(h ^ text.charCodeAt(i), 0x01000193);
	return h >>> 0;
};
const unit = (key: string): number => {
	let t = (hash(key) + 0x6d2b79f5) | 0;
	t = Math.imul(t ^ (t >>> 15), t | 1);
	t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
	return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};

const resolverOf = (r: any): ExprResolver => {
	const own = <T>(map: Record<string, T> | undefined, key: string): T | undefined => (map && Object.hasOwn(map, key) ? map[key] : undefined);
	return {
		name: (path) => own(r?.names, path.join('.')),
		call: (name, args) => own(r?.calls, `${name}(${JSON.stringify(args).slice(1, -1)})`),
		visit: (index) => own(r?.visits, String(index)) ?? 0,
		seed: r?.seed,
		language: r?.language,
	};
};

test('analysis and spelling vectors', () => {
	for (const c of v.analyseText) assert.deepEqual(analyseText(c.text, c.options), c.expect, c.text);
	for (const c of v.analyseExpression) assert.deepEqual(analyseExpression(c.source, c.options), c.expect, c.source);
	for (const c of v.didYouMean) assert.equal(didYouMean(c.word, c.candidates) ?? null, c.expect);
	for (const c of v.editDistance) assert.equal(editDistance(c.a, c.b), c.expect);
	for (const c of v.exprMessage) assert.equal(exprMessage(c.problem), c.expect);
});

test('parseExpression', () => {
	for (const c of v.parseExpression) {
		const got = parseExpression(c.source);
		assert.deepEqual({ expr: got.expr ?? null, problems: got.problems }, c.expect, JSON.stringify(c));
	}
});
test('parseText', () => {
	for (const c of v.parseText) {
		const got = parseText(c.text);
		assert.deepEqual({ nodes: got.nodes, problems: got.problems, constructs: got.constructs, lists: got.lists }, c.expect, JSON.stringify(c));
	}
});
test('evaluateText', () => {
	for (const c of v.evaluateText) assert.deepEqual(evaluateText(c.text, resolverOf(c.resolver)), c.expect, JSON.stringify(c));
});
test('evaluateExpression', () => {
	for (const c of v.evaluateExpression) {
		const got = evaluateExpression(c.source, resolverOf(c.resolver));
		assert.deepEqual({ ...(got.value === undefined ? { missing: true } : { value: got.value }), problems: got.problems }, c.expect, JSON.stringify(c));
	}
});
test('showValue', () => {
	for (const c of v.showValue) assert.equal(showValue(c.missing ? undefined : c.value), c.expect, JSON.stringify(c));
});
test('EXPR_IMPLS', () => {
	for (const c of v.impls) {
		const ctx: ExprImplContext = { language: c.language ?? 'en', random: () => unit(`${c.seed ?? ''}:${c.at ?? 0}`), show: showValue };
		const got = EXPR_IMPLS[c.name]?.(c.args as ExprValue[], ctx);
		assert.deepEqual(got === undefined || (typeof got === 'number' && !Number.isFinite(got)) ? { missing: true } : { value: got }, c.expect, JSON.stringify(c));
	}
});
test('registry', () => {
	const registry = {
		functions: EXPR_FUNCTIONS.map((f) => ({ name: f.name, params: f.params, variadic: !!f.variadic, result: f.result, state: !!f.state })),
		namespaces: EXPR_NAMESPACES.map((ns) => ({ name: ns.name, members: ns.members.map((m) => ({ name: m.name, kind: m.kind, type: m.type, params: m.params ?? [] })) })),
	};
	assert.deepEqual(registry, v.registry);
});
