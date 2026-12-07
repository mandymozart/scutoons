// The XR dialect's shared vectors (server/schema/tables/xr-expr.vectors.json): what the copied OSCT engine's
// expressions.ts answers, replayed by the core (deck/story/src/expr/xr_tests.rs) and by the wasm getters
// (shared/content/test/xr-expressions.test.ts).
//   node --experimental-transform-types --no-warnings scripts/gen-xr-expr-vectors.ts          writes the file
//   … scripts/gen-xr-expr-vectors.ts --check                                                  compares only
// The expectations always come from the copied TypeScript, never from the core. Once that copy is gone, this script
// goes with it and the file is frozen.
import { readFileSync, writeFileSync } from 'node:fs';
import * as xr from '../shared/xr-engine/osct/shared/text/expressions.ts';

const FILE = new URL('../server/schema/tables/xr-expr.vectors.json', import.meta.url);
const n = (count: number, text: string) => text.repeat(count);
const bs = '\\';

/** a long text is stored as `{ "$repeat": [[text, times], …] }` (both replays expand it) */
function pack(value: unknown): unknown {
	if (typeof value === 'string' && value.length > 300) {
		const runs: [string, number][] = [];
		let from = 0;
		for (const run of value.matchAll(/(.{1,4}?)\1{19,}/gsu)) {
			if (run.index > from) runs.push([value.slice(from, run.index), 1]);
			runs.push([run[1], run[0].length / run[1].length]);
			from = run.index + run[0].length;
		}
		if (from < value.length) runs.push([value.slice(from), 1]);
		return { $repeat: runs };
	}
	if (Array.isArray(value)) return value.map(pack);
	if (value && typeof value === 'object') return Object.fromEntries(Object.entries(value).map(([key, v]) => [key, pack(v)]));
	return value;
}

const VARS: Record<string, unknown> = {
	hasKey: true, door: false, tries: 3, zero: 0, half: 0.5, third: 1 / 3, noise: 0.1 + 0.2, big: 1e21, tiny: 1e-7, negative: -2.5,
	mood: 'happy', empty: '', name: 'Ada *B* [c](d) <e> `f` _g_ ' + bs, digits: '3', Größe: 4, 名前: 'ねこ', cat: '🐱', nothing: null, thing: { a: 1 }, list: [1],
	long: n(2100, 'x')
};
const lookup = (name: string) => (Object.hasOwn(VARS, name) ? VARS[name] : undefined);

const EXPRESSIONS = [
	// values, names, precedence
	'1', '2.50', '007', '"text"', '""', 'true', 'false', 'hasKey', 'door', 'truely', 'Größe', '名前', 'cat', '_x', 'x1', 'a b', '1 2', '1.', '.5', '1.5.2',
	'1 + 2 * 3', '(1 + 2) * 3', '2 - 1 - 1', '2 - 1 + 1', '8 / 2 * 2', '7 % 4', '7 mod 4', '-7 % 4', '7 % -4', '- - 2', '!!hasKey', 'not not door', 'not hasKey', '!door && hasKey',
	'hasKey && tries > 2', 'hasKey and tries > 2 or door', 'door || hasKey && door', 'mood == "happy" || !door', ' \t\r\n hasKey \n',
	// ink's values
	'1 == 1', '1 == true', 'hasKey == 1', 'tries == digits', 'digits == 3', 'mood != "sad"', '"a" + 1', '1 + "a"', '"a" + true', 'mood + missing', '"1.50" == 1.5', 'third + ""', 'noise + ""', 'big + ""', 'tiny + ""',
	'half + half', 'negative', '-negative', '-hasKey', 'hasKey + hasKey', 'third * 3 == 1', 'noise', 'third', 'noise == 0.3', '0.1 + 0.2 == noise', 'long', 'long + "y"', 'long == ""',
	// not set
	'missing', 'nothing', 'thing', 'list', 'missing == missing', 'missing == other', 'missing == 0', 'missing != ""', 'missing < 1', 'missing + 1', '-missing', '!missing', 'missing && hasKey', 'hasKey || missing', 'door && missing', 'missing > 1 || hasKey', '__proto__', 'constructor',
	// cannot be evaluated
	'1 / 0', '1 % zero', 'tries / zero > 1', 'door && 1 / 0', 'hasKey || 1 / 0', 'mood < 1', 'mood > "a"', 'mood * 2', '"a" - "b"', '-mood', 'missing < "a"', n(300, '9') + ' * ' + n(100, '9'),
	// no functions, no dotted names
	'clock(tries)', 'has("key")', 'random()', 'inventory.has("x")', 'f(g(1), a.b)', 'f(1, 2) + a.b.c', 'map.total', 'a.b == 1', '!a.b', '-f(1)', 'f (1)', 'f(1', 'f(1 2)', 'f(,)', 'f(1,)', 'a . b', 'a.1', 'a.', 'and.or', 'a.and', 'true(1)', 'true.x',
	// does not parse
	'', ' ', ' \n\t ', '\u00a0', '\ufeff', '=', 'a = 1', 'a === 1', 'a ? b', 'a ^ b', 'a & b', 'a | b', 'a # b', 'a 🐱 b', '🐱', "'x'", '"open', '"open' + bs, '"a' + bs + '"b"', '"a' + bs + bs + '"', '"a' + bs + 'n"', '"🐱ß" + cat', '(', ')', '()', '(1', '(1 2)', '((1)', '1)', '1 +', '+ 1', '* 1', '1 + * 2', 'not', 'and', 'a and', '{a}', 'a }', 'a: b', 'a, b', '1 2 3', 'a b = c', 'a =', '1 "open',
	// limits: 500 characters, depth 32, 64 nodes
	'"' + n(498, 'a') + '"', '"' + n(499, 'a') + '"', '   "' + n(498, 'a') + '"', 'a' + n(499, ' ') + '+ 1', n(500, 'a'), n(501, 'a'),
	n(31, '(') + '1' + n(31, ')'), n(32, '(') + '1' + n(32, ')'), n(31, '!') + 'a', n(32, '!') + 'a', n(31, '- ') + '1', n(32, 'f(') + '1' + n(32, ')'),
	'1' + n(31, '+1'), '1' + n(32, '+1'), 'hasKey' + n(31, ' && hasKey'), 'hasKey' + n(32, ' && hasKey')
];

/** parsed once, evaluated against other variables; a parsed tree is taken as it is, its problems are not asked again */
const TREES = ['hasKey && tries > 2', 'tries + 1', 'mood + "!"', '-(tries - 5) * 2', '!door', 'map.total', 'map.total == missing', 'clock(tries)', 'hasKey || clock(1 / 0)', 'door || clock(1 / 0)', '1 / zero', 'mood < 1', 'missing', '2.5', '"🐱"'];

const TEXTS = [
	'', 'plain', 'a  b \n  c ', '  no braces  ', 'x | y', '*bold* [a](b)',
	'{hasKey}', 'You have {tries} tries.', '{ tries }', '{half} {third} {noise} {big} {tiny} {negative}', '{missing}', 'a {missing} b', '{name}', '{"*x*" + 1}', '{mood}{mood}', '{名前} {cat} {Größe}', '{long}',
	'{tries > 2: Try the door.}', '{tries > 5: Try the door.}', '{hasKey: You have it.|Not yet.}', '{door: open|closed}', '{name: {name}|friend}', '{missing: {missing}|friend}', '{hasKey:}', '{hasKey:|no}', '{door:|no}', '{hasKey: a|b|c}', '{hasKey: a|b|c', '{hasKey: a', '{hasKey: a|b',
	'{hasKey: *bold* {mood}|_x_}', '{hasKey: {door: a|{tries > 2: deep|no}}|c}', '{hasKey: a' + bs + '|b' + bs + '}c|d}', '{"a|b"}', '{"a}b"}', '{"a:b": x}', '{"a|b": x|y}',
	// Markdown: only { } | are escaped here, every other backslash stays
	bs + '{a' + bs + '}', bs + '|', bs + '*x' + bs + '*', bs + bs, bs + bs + '{mood}', bs + bs + bs + '{mood}', 'a' + bs, '{mood}' + bs, bs + 'n', bs + '🐱', 'a  b ' + bs + '{', '  {mood}  x \n\t y  {mood} \n   ', '{mood}\r\n x', '{mood}\u00a0 x',
	// no lists
	'{a|b}', '{&a|b}', '{~a|b}', '{!a|b}', '{!door}', '{$a|b}', '{ &a|b}', '{a||b}', '{door||hasKey}', '{&a|{b|c}} d', '{&a', '{&a' + bs + '}b} c', '{|}', '{a b|{c|d}}', '{{a}}', '{a|{', '{hasKey and door}', '{~!a|b}',
	// no functions, no dotted names
	'{clock(tries)}', '{clock(tries): a|b}', '{map.total}', '{map.total: a|b}', 'a {f(1 / 0)} b',
	// problems
	'{}', '{ }', '{\u00a0}', '{', '}', 'a } b', '{mood', '{mood} }', '{a = 1}', '{a b}', '{a b = c}', '{1 / 0}', 'a {1 / zero: x|y} b', '{mood < 1}', '{"open}', '{a ? b}', '{🐱}', '{(1}', '{1 +}', '{: x}', '{mood {mood}}', '{a b: {c}}',
	// limits: 50 constructs, depth 32, 100 problems, 50 000 characters
	n(50, '{tries}'), n(51, '{tries}'), n(51, '{hasKey: a}') + ' b', n(32, '{hasKey: ') + 'x' + n(32, '}'), n(33, '{hasKey: ') + 'x' + n(33, '}') + ' y', n(101, '}'), '{"' + n(498, 'a') + '"}', '{"' + n(499, 'a') + '"}',
	'{tries}' + n(9993, 'a'), '{tries}' + n(9994, 'a'), '{tries}' + n(49993, 'a'), '{tries}' + n(49994, 'a'), bs + '{' + n(49999, 'a'), n(50001, 'a') + bs + '*', n(50001, 'a'), '{hasKey: ' + n(2500, 'b') + '}'
];

const SHOWN: unknown[] = [0, 1, -1, 1.5, 0.1 + 0.2, 1 / 3, 2 / 3, 1e20, 1e21, 1e-6, 1e-7, 1.5e-9, 123456789.123456789, 5e-324, 1.7976931348623157e308, true, false, '', 'a *b*'];

/** where the core answers otherwise than the copied TypeScript – never asserted as parity; `core` is the core's own */
const KNOWN_DIFFERENCES = [
	{ why: 'a tie at the 12th digit: JS rounds up, the core to even', kind: 'showValue', value: 123456789012.5, expect: xr.showValue(123456789012.5), core: '123456789012' },
	{ why: 'a combining mark in a name: JS takes letters and digits only, the core every alphabetic character', kind: 'parse', source: 'नाम', expect: xr.parseExpression('नाम').problems[0]?.code, core: null },
	{ why: 'a byte order mark is blank in JS, a character in the core', kind: 'text', source: '{\ufeff}', expect: xr.parseText('{\ufeff}').problems[0]?.code, core: 'unexpected-char' },
	{ why: 'a literal past 1.8e308 is infinite; it crosses the JSON boundary as 0', kind: 'number', source: n(310, '9'), expect: String(xr.evaluateExpression(n(310, '9'), lookup).value), core: 0 }
];

const unique = (sources: string[]) => [...new Set(sources)];
const result = (r: xr.ExpressionResult) => ({ ok: r.ok, value: r.value ?? null, problems: r.problems });

const vectors = pack({
	source: 'scripts/gen-xr-expr-vectors.ts over shared/xr-engine/osct/shared/text/expressions.ts (OSCT e7852303)',
	limits: xr.EXPR_LIMITS,
	variables: VARS,
	expressions: unique(EXPRESSIONS).map((source) => ({ source, parse: xr.parseExpression(source), reads: xr.expressionVariables(source), evaluate: result(xr.evaluateExpression(source, lookup)) })),
	trees: TREES.map((source) => {
		const expr = xr.parseExpression(source).expr!;
		const other: Record<string, unknown> = { tries: 9, mood: 'sad', door: true };
		return { source, expr, evaluate: result(xr.evaluateExpression(expr, lookup)), other, otherwise: result(xr.evaluateExpression(expr, (name) => other[name])) };
	}),
	texts: unique(TEXTS).map((text) => ({ text, parse: xr.parseText(text), reads: xr.textVariables(text), evaluate: xr.evaluateText(text, lookup) })),
	showValue: SHOWN.map((value) => ({ value, expect: xr.showValue(value as xr.ExprValue), truthy: xr.isTruthy(value as xr.ExprValue) })),
	messages: [
		...['unterminated-string', 'single-equals', 'unsupported-operator', 'unexpected-char', 'unexpected', 'too-long', 'too-many-nodes', 'too-deep', 'missing-paren', 'expected-value', 'stray-close', 'missing-close', 'empty-braces', 'too-many-constructs', 'text-too-long', 'conditional-too-many', 'unsupported-list', 'unknown-function', 'dotted-name', 'empty-expression', 'missing-value', 'not-a-number', 'compare-text', 'division-by-zero', 'no-such-code'].map((code) => ({ code, args: ['{1}$&'] })),
		{ code: 'unexpected' }
	].map((problem) => ({ problem, expect: xr.exprMessage(problem) })),
	knownDifferences: KNOWN_DIFFERENCES
});

const line = (value: unknown) => JSON.stringify(value);
const text = `{\n${Object.entries(vectors as Record<string, unknown>)
	.map(([key, value]) => `\t${line(key)}: ${Array.isArray(value) ? `[\n${value.map((v) => `\t\t${line(v)}`).join(',\n')}\n\t]` : line(value)}`)
	.join(',\n')}\n}\n`;

if (process.argv.includes('--check')) {
	if (readFileSync(FILE, 'utf8').replace(/\r\n/g, '\n') !== text) throw new Error('server/schema/tables/xr-expr.vectors.json is not what the copied expressions.ts answers');
	console.log('xr-expr vectors: the copied expressions.ts still answers them');
} else writeFileSync(FILE, text);
