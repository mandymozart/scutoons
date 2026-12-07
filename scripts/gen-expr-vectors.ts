// vectors frozen — generated from TS pre-flag-day
// Historical generator for server/schema/tables/expr.vectors.json; do not regenerate from the core under test.
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

// the TS twin modules these names came from are deleted (#1169 flag day); they resolve to the core-backed
// adapters now – running this file regenerates from the core under test, which the header forbids. Kept for provenance.
// `EXPR_IMPLS` / `ExprImplContext` had no public replacement (the core's impls are not a getter): the impl-cases
// section below cannot run anymore – frozen.
import {
	type Content,
	type Expr,
	type ExprProblem,
	type TextNode,
	analyseText,
	analyseExpression,
	didYouMean,
	editDistance,
	exprMessage,
	parseExpression,
	parseText,
	evaluateExpression,
	evaluateText,
	showValue,
	exprFunctions,
	exprNamespaces,
	type ExprResolver,
	type ExprValue
} from '../shared/content/src/index.ts';
// frozen aliases of the deleted registry constants (only read while regenerating, which the header forbids)
const EXPR_FUNCTIONS = exprFunctions();
const EXPR_NAMESPACES = exprNamespaces();
type ExprImplContext = { random: () => number; language?: string };
const EXPR_IMPLS: Record<string, (args: ExprValue[], ctx: ExprImplContext) => ExprValue> = {};

// the seeded unit interval of evaluate.ts (private there – kept equal; the impls only need `ctx.random`)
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

const OUT = join(fileURLToPath(new URL('.', import.meta.url)), '../server/schema/tables/expr.vectors.json');

// ── the ASTs as JSON (deck/story/src/expr/tests.rs writes the same shape) ────────────────────────────────────

const exprJson = (e: Expr): unknown => ({ ...e });
const contentJson = (c: Content): unknown => ({ start: c.start, end: c.end, nodes: c.nodes.map(nodeJson) });
const nodeJson = (n: TextNode): unknown => ({ ...n, ...(n.type === 'print' ? { expr: exprJson(n.expr) } : n.type === 'cond' ? { cond: exprJson(n.cond), then: contentJson(n.then), else: n.else ? contentJson(n.else) : null } : n.type === 'list' ? { items: n.items.map(contentJson) } : {}) });

// ── a resolver from plain data (the fixture convention: names / calls / visits objects, seed, language) ─────

const resolverOf = (r: { names?: Record<string, ExprValue>; calls?: Record<string, ExprValue>; visits?: Record<string, number>; seed?: string | number; language?: string } | undefined): ExprResolver => {
	const own = <T>(map: Record<string, T> | undefined, key: string): T | undefined => (map && Object.hasOwn(map, key) ? map[key] : undefined);
	return {
		name: (path) => own(r?.names, path.join('.')),
		call: (name, args) => own(r?.calls, `${name}(${JSON.stringify(args).slice(1, -1)})`),
		visit: (index) => own(r?.visits, String(index)) ?? 0,
		seed: r?.seed,
		language: r?.language,
	};
};

const R = {
	names: {
		coins: 3,
		one: 1,
		zero: 0,
		time: 330,
		name: 'Pope',
		empty: '',
		yes: true,
		no: false,
		half: 2.5,
		five: '5',
		'map.total': 12,
		'map.here': 'lake',
		'reader.name': 'mia',
		'now.hour': 21,
		'stats.testo': 7,
		münze: 11,
	},
	calls: {
		'has("cucumber")': true,
		'has("onion")': false,
		'count_of("coin")': 4,
		'read_chapter(2)': true,
		'inventory.has("cucumber")': true,
		'inventory.count("coin")': 4,
		'resolved("ev-lake")': true,
		'count("ev-lake")': 2,
		'read.chapter(1)': true,
	},
	visits: {},
	seed: 'reader-1:text-9',
	language: 'en',
};

// ── the cases ──────────────────────────────────────────────────────────────────────────────────────────────

const parseExpressionSources = [
	// arithmetic / precedence
	'1+2*3', '2-3-4', '-1+2', '10-4+2', '2*3%4', '1+2==3', '(1+2)*3', '8/2/2', '9%4',
	// logic / words
	'a or b and c', 'a && b || c', 'not x', '!!x', 'not not x', 'a and b', 'x or y', 'a mod b',
	// comparisons
	'x==y', 'x!=y', 'a<b', 'a<=b', 'a>b', 'a>=b', '1<2==true',
	// unary / parens / calls
	'-x', '!y', '(-x)', '((a))', 'clock(330)', 'min(1,2,3)', 'inventory.has("x")', 'f()', 'not has("x")',
	// names
	'coins', 'map.total', 'a.b.c', 'global.coins', 'reader.name', 'münze',
	// literals
	'42', '3.14', '"hey"', '"a\\"b"', '"a\\\\b"', 'true', 'false',
	// malformed / edges
	'', ' ', '1 = 1', 'a ? b', 'a ^ b', '@', '1 +', '(', 'a(', '"unclosed', '{x}', 'a..b', '1.2.3', 'a b', 'x ||', 'f(1,)', 'f(,)', '💥',
	// deep / long / many
	'(' .repeat(20) + 'x' + ')'.repeat(20),
	'1' + '+1'.repeat(80),
	'x' + '+x'.repeat(40),
];

const parseTextTexts = [
	// plain and escapes
	'Hello.', 'no constructs here', 'a \\{not} b', 'a \\} b', 'a \\| b', 'a \\\\ b', 'a \\x b', 'ends \\',
	// print
	'You have {coins} coins.', '{name}!', '{coins+1}', '{time:clock}', '{münze}', '{}', '{ }',
	// conditionals
	'{coins: yes|no}', '{coins:yes}', '{x: a|b|c}', '{a: {b|x}}', '{x: {y: inner|other}|rest}', '{x:}', '{x: |else}',
	// lists – every mark
	'{a|b}', '{$a|b}', '{&a|b}', '{~a|b}', '{!a}', '{!a|b}', '{~!a|b}', '{!~a|b}', '{~$a|b}', '{$~a|b}', '{&a}', '{~a}', '{a|}', '{|a}', '{a|b|c}',
	// mark quirks
	'{x||y}', '{x | | y}', '{^a|b}', '{~~~a|b}', '{!~!a|b}',
	// malformed
	'}', 'a } b', '{a', '{a|b', '{a:', '{a: t|e|x}', '{a. b}', '{=x}', '{?x}', '{@x}', '{x y}',
	// nesting and spans
	'pre {a|b {c: x|y}} post', '💥 before {coins} after', 'héllo {münze} wörld', '{💥: a|b}',
	// counts
	'{a}{b}{c}',
	'{a:{b:{c:{d:{e:{f:{g:{h:{i:{j:{k:{l:{m:{n:{o:{p:{q:{r:{s:{t:{u:{v:{w:{x:{y:{z:{a1:{b1:{c1:{d1:{e1:{f1:{g1:deep|other}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}}',
];

const evaluateTextCases = [
	{ text: 'Hello {name}!', r: R },
	{ text: 'You have {coins} coins.', r: R },
	{ text: '{missing}', r: R },
	{ text: '{name + " the Great"}', r: R },
	{ text: '{five + 1}', r: R },
	{ text: '{coins + 1}', r: R },
	{ text: '{0.1 + 0.2}', r: R },
	{ text: '{1 / 3}', r: R },
	{ text: '{999999999999999 * 9999999}', r: R },
	{ text: '{1000000 * 1000000}', r: R },
	{ text: '{coins == "3"}', r: R },
	{ text: '{five == 5}', r: R },
	{ text: '{missing == missing2}', r: R },
	{ text: '{true == 1}', r: R },
	{ text: '{"x" < "y"}', r: R },
	{ text: '{"a" - 1}', r: R },
	{ text: '{-"a"}', r: R },
	{ text: '{-missing}', r: R },
	{ text: '{1 / 0}', r: R },
	{ text: '{1 % 0}', r: R },
	{ text: '{!""}', r: R },
	{ text: '{!name}', r: R },
	{ text: '{!empty}', r: R },
	{ text: '{coins > 2 and name}', r: R },
	{ text: '{coins > 2 && missing2 || "fallback"}', r: R },
	{ text: '{zero or coins}', r: R },
	{ text: '{map.total} places, here {map.here}', r: R },
	{ text: '{now.hour}h', r: R },
	// functions
	{ text: '{clock(time)}', r: R },
	{ text: '{clock(390)}', r: R },
	{ text: '{clock(-30)}', r: R },
	{ text: '{clock(1440)}', r: R },
	{ text: '{clock(1445)}', r: R },
	{ text: '{clock(720.4)}', r: R },
	{ text: '{clock(-0.5)}', r: R },
	{ text: '{clock(-30.5)}', r: R },
	{ text: '{upper("hey")}', r: R },
	{ text: '{upper("straße")}', r: R },
	{ text: '{lower("HEY You")}', r: R },
	{ text: '{capitalize(reader.name)}', r: R },
	{ text: '{capitalize(" mia")}', r: R },
	{ text: '{number(1234.5)}', r: { ...R, language: 'en' } },
	{ text: '{number(1234.5)}', r: { ...R, language: 'de' } },
	{ text: '{number(0.12345)}', r: { ...R, language: 'en' } },
	{ text: '{number(-12345.678)}', r: { ...R, language: 'de' } },
	{ text: '{min(3, 1, 2)}', r: R },
	{ text: '{min(5)}', r: R },
	{ text: '{min()}', r: R },
	{ text: '{min(1, "x")}', r: R },
	{ text: '{max(0, coins - 5)}', r: R },
	{ text: '{round(2.5)}', r: R },
	{ text: '{round(-2.5)}', r: R },
	{ text: '{round(0.4999)}', r: R },
	{ text: '{floor(2.9)}', r: R },
	{ text: '{floor(-0.5)}', r: R },
	{ text: '{random(1, 6)}', r: R },
	{ text: '{random(6, 1)}', r: R },
	{ text: '{random(3, 3)}', r: R },
	{ text: '{random(1, 6)}', r: { ...R, seed: 'other:seed' } },
	{ text: '{random(5)}', r: R },
	{ text: '{has("cucumber"): You smell of cucumber.|No cucumber.}', r: R },
	{ text: '{has("onion"): onion|no onion}', r: R },
	{ text: '{inventory.has("cucumber"): inv yes|inv no}', r: R },
	{ text: '{read_chapter(2): Remember the lake?|First time here.}', r: R },
	{ text: '{count("ev-lake")} times', r: R },
	{ text: '{unknownfn(1)}', r: R },
	{ text: '{has("noway")}', r: R },
	// conditionals and truthiness
	{ text: '{coins: rich|poor}', r: R },
	{ text: '{zero: yes|no}', r: R },
	{ text: '{empty: yes|no}', r: R },
	{ text: '{missing: yes|no}', r: R },
	{ text: '{time:clock}', r: R },
	// lists and visits
	{ text: '{a|b|c}', r: { ...R, visits: { '0': 0 } } },
	{ text: '{a|b|c}', r: { ...R, visits: { '0': 1 } } },
	{ text: '{a|b|c}', r: { ...R, visits: { '0': 5 } } },
	{ text: '{&a|b|c}', r: { ...R, visits: { '0': 4 } } },
	{ text: '{!a|b|c}', r: { ...R, visits: { '0': 2 } } },
	{ text: '{!a|b|c}', r: { ...R, visits: { '0': 3 } } },
	{ text: '{~a|b|c}', r: { ...R, visits: { '0': 0 } } },
	{ text: '{~a|b|c}', r: { ...R, visits: { '0': 1 } } },
	{ text: '{~a|b|c}', r: { ...R, visits: { '0': 3 } } },
	{ text: '{~!a|b|c}', r: { ...R, visits: { '0': 3 } } },
	{ text: '{~$a|b|c}', r: { ...R, visits: { '0': 0 } } },
	{ text: '{~$a|b|c}', r: { ...R, visits: { '0': 2 } } },
	{ text: '{x||y}', r: { ...R, visits: { '0': 0 } } },
	{ text: '{x||y}', r: { ...R, visits: { '0': 1 } } },
	{ text: '{x||y}', r: { ...R, visits: { '0': 2 } } },
	{ text: '{!x}', r: { ...R, visits: { '0': 0 } } },
	{ text: '{!x}', r: { ...R, visits: { '0': 1 } } },
	{ text: '{a|b} and {c|d}', r: { ...R, visits: { '0': 1, '1': 0 } } },
	// tidy / output
	{ text: 'a   {coins}   b', r: R },
	{ text: '  {name}  ', r: R },
	{ text: 'line one  \n  line {one} two  ', r: R },
	{ text: '{true} {false} {0.5} {"txt"}', r: R },
	// malformed at runtime (parse problems stay errors and the node renders nothing)
	{ text: 'a { b', r: R },
	{ text: 'a } b', r: R },
	{ text: '{}', r: R },
	{ text: '{=x}', r: R },
	{ text: '💥{coins}💥', r: R },
	{ text: '{münze} Müenzen', r: R },
];

const evaluateExpressionCases = [
	{ source: 'coins + 1', r: R },
	{ source: 'coins > 2 and name == "Pope"', r: R },
	{ source: 'has("cucumber")', r: R },
	{ source: 'read.chapter(1)', r: R },
	{ source: 'count("ev-lake") >= 2', r: R },
	{ source: '', r: R },
	{ source: '(', r: R },
	{ source: 'a b', r: R },
	{ source: 'true', r: R },
	{ source: 'missing', r: R },
	{ source: 'missing > 0', r: R },
	{ source: '1/0', r: R },
	{ source: '"a" < "b"', r: R },
	{ source: 'random(1,6) == 4', r: R },
];

const showValueCases = [
	{ value: 0 }, { value: -0.0 }, { value: 2.5 }, { value: -2.5 }, { value: 100 },
	{ value: 0.30000000000000004 }, { value: 1 / 3 }, { value: 1e21 }, { value: 1e-7 }, { value: 1e-6 },
	{ value: 'a text' }, { value: '' }, { value: true }, { value: false }, { missing: true },
	{ value: 'x'.repeat(2100) },
];

const implCases = [
	{ name: 'clock', args: [330] }, { name: 'clock', args: [0] }, { name: 'clock', args: [-30] },
	{ name: 'clock', args: [1440] }, { name: 'clock', args: [1445] }, { name: 'clock', args: [720.4] },
	{ name: 'clock', args: ['x'] }, { name: 'clock', args: [true] }, { name: 'clock', args: [] },
	{ name: 'clock', args: [-0.5] }, { name: 'clock', args: [-30.5] }, { name: 'clock', args: [1e20] },
	{ name: 'upper', args: ['straße'], language: 'de' }, { name: 'upper', args: ['hey'], language: 'en' }, { name: 'upper', args: [12] },
	{ name: 'lower', args: ['HEY You'] }, { name: 'lower', args: [true] },
	{ name: 'capitalize', args: ['mia'] }, { name: 'capitalize', args: [' mia'] }, { name: 'capitalize', args: [''] }, { name: 'capitalize', args: [42] }, { name: 'capitalize', args: ['💥pop'] },
	{ name: 'number', args: [1234.5], language: 'en' }, { name: 'number', args: [1234.5], language: 'de' },
	{ name: 'number', args: [0.12345], language: 'en' }, { name: 'number', args: [-12345.678], language: 'de' },
	{ name: 'number', args: [1000000], language: 'de' }, { name: 'number', args: ['x'] },
	{ name: 'min', args: [3, 1, 2] }, { name: 'min', args: [5] }, { name: 'min', args: [] }, { name: 'min', args: [1, 'x'] }, { name: 'min', args: [true, 2] },
	{ name: 'max', args: [0, -5] }, { name: 'max', args: [false, 2] },
	{ name: 'round', args: [2.5] }, { name: 'round', args: [-2.5] }, { name: 'round', args: [0.4999] }, { name: 'round', args: [2.4999999999999996] },
	{ name: 'floor', args: [2.9] }, { name: 'floor', args: [-0.5] }, { name: 'floor', args: [3] },
	{ name: 'random', args: [1, 6], seed: 's:1', at: 40 }, { name: 'random', args: [6, 1], seed: 's:1', at: 40 },
	{ name: 'random', args: [3, 3], seed: 's:1', at: 40 }, { name: 'random', args: [1, 6], seed: 's:2', at: 40 },
	{ name: 'random', args: [1.2, 6.8], seed: 's:1', at: 40 }, { name: 'random', args: [7, 6], seed: 's:1', at: 40 },
	{ name: 'random', args: [5], seed: 's:1', at: 40 },
];

// ── build the file ─────────────────────────────────────────────────────────────────────────────────────────

const analysisOptions = { knownNames: ['coins', 'global.coins', 'time'], knownItems: ['coin', 'cucumber'] };
const analysisExtras = ['{coin}', '{coinz}', '{global.coinz}', '{inventory.cucumbr}', '{reader.nam}', '{reader}', '{clock}', '{map.total()}', '{clok(1)}', '{min(1)}', '{clock("bad")}', '{clock(true)}', '{clock(coins)} {clock(coins)} {clock(1)}', '{x||y}', '{!x}', '😀 {time:clock}'];
const file = {
	analyseText: [...parseTextTexts, ...analysisExtras].map(text => ({ text, options: analysisOptions, expect: analyseText(text, analysisOptions) })),
	analyseExpression: [...parseExpressionSources, 'map.totl + coinz', 'clok(1)', 'clock("x")', 'inventory.cucumbr'].map(source => ({ source, options: analysisOptions, expect: analyseExpression(source, analysisOptions) })),
	didYouMean: [['coinz', ['coins', 'coin']], ['ab', ['ac']], ['MAP.TOTL', ['map.total']], ['abc', ['abd', 'abe']], ['😀a', ['😀b']]].map(([word, candidates]) => ({ word, candidates, expect: didYouMean(word as string, candidates as string[]) ?? null })),
	editDistance: [['😀a', '😀b'], ['coins', 'coin'], ['', 'abc']].map(([a, b]) => ({ a, b, expect: editDistance(a, b) })),
	exprMessage: [{ code: 'unknown-name', args: ['{0}'], suggestion: 'coins' }, { code: 'unknown-code' }, { code: 'old-clock-syntax', args: ['time'] }].map(problem => ({ problem, expect: exprMessage(problem) })),
	description:
		"The complete expr port: parse trees and positions, analyser diagnostics and ordered reads, spelling suggestions, evaluation, showValue and registry implementations. `undefined` is marked with `missing: true`. Run by deck-story and shared/content.",
	parseExpression: parseExpressionSources.map((source) => {
		const p = parseExpression(source);
		return { source, expect: { expr: p.expr ? exprJson(p.expr) : null, problems: p.problems } };
	}),
	parseText: parseTextTexts.map((text) => {
		const p = parseText(text);
		return { text, expect: { nodes: p.nodes.map(nodeJson), problems: p.problems, constructs: p.constructs, lists: p.lists } };
	}),
	evaluateText: evaluateTextCases.map(({ text, r }) => {
		const out = evaluateText(text, resolverOf(r));
		return { text, resolver: r, expect: { text: out.text, problems: out.problems, visited: out.visited } };
	}),
	evaluateExpression: evaluateExpressionCases.map(({ source, r }) => {
		const out = evaluateExpression(source, resolverOf(r));
		return {
			source,
			resolver: r,
			expect: { ...(out.value === undefined ? { missing: true } : { value: out.value }), problems: out.problems },
		};
	}),
	showValue: showValueCases.map((c) => ({
		...('missing' in c ? { missing: true } : { value: c.value }),
		expect: showValue('missing' in c ? undefined : (c.value as ExprValue)),
	})),
	impls: implCases.map((c) => {
		const ctx: ExprImplContext = {
			language: c.language ?? 'en',
			random: () => unit(`${c.seed ?? ''}:${c.at ?? 0}`),
			show: showValue,
		};
		const value = EXPR_IMPLS[c.name]?.(c.args as ExprValue[], ctx);
		return {
			...c,
			// `undefined` and non-finite numbers are the same "can't use these arguments" after evaluate's clean
			expect: value === undefined || (typeof value === 'number' && !Number.isFinite(value)) ? { missing: true } : { value },
		};
	}),
	registry: {
		functions: EXPR_FUNCTIONS.map((f) => ({ name: f.name, params: f.params, variadic: !!f.variadic, result: f.result, state: !!f.state })),
		namespaces: EXPR_NAMESPACES.map((ns) => ({ name: ns.name, members: ns.members.map((m) => ({ name: m.name, kind: m.kind, type: m.type, params: m.params ?? [] })) })),
	},
};

writeFileSync(OUT, JSON.stringify(file, null, '\t') + '\n');
console.log(`wrote ${OUT}: ${file.parseExpression.length} parseExpression, ${file.parseText.length} parseText, ${file.evaluateText.length} evaluateText, ${file.evaluateExpression.length} evaluateExpression, ${file.showValue.length} showValue, ${file.impls.length} impls`);
