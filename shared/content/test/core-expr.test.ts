// The installed core's expr getters replay the shared vectors (server/schema/tables/expr.vectors.json) through
// the core-getters adapters – including the resolver `requests` loop, which the map resolver exercises exactly
// like a live resolver (absent keys are asked, answered, asked no more). `npm test -w shared/content`
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { loadContentCore } from '@scutoons/live-deck/content-core';
import {
	analyseExpression,
	analyseText,
	evaluateExpression,
	evaluateText,
	exprFunctions,
	exprNamespaces,
	isTruthy,
	parseExpression,
	parseText,
	showValue,
	type ExprResolver,
	type ExprValue
} from '../src/core-getters.ts';
// `ts*` aliases are the public API (core-backed since cut 15) – the vectors keep the old expectations.
import { evaluateExpression as tsEvaluateExpression, evaluateText as tsEvaluateText } from '../src/index.ts';
import {
	deadThings as coreDeadThings,
	groupLayout as coreGroupLayout,
	incomingJumps as coreIncomingJumps,
	rendererOf as coreRendererOf,
	toonFacts as coreToonFacts,
	variablesElsewhere as coreVariablesElsewhere
} from '../src/core-getters.ts';
import { deadThings, groupLayout, incomingJumps, rendererOf, toonFacts, variablesElsewhere } from '../src/index.ts';

await loadContentCore({ bytes: readFileSync(new URL('../../live-deck/wasm/space_web_bg.wasm', import.meta.url)) });

const v = JSON.parse(readFileSync(new URL('../../../server/schema/tables/expr.vectors.json', import.meta.url), 'utf8'));

/** the vectors' resolver data as a live ExprResolver (the same shape expr-vectors.test.ts builds) */
const resolverOf = (r: any, asked?: { names: string[]; calls: string[]; visits: number[] }): ExprResolver => {
	const own = <T>(map: Record<string, T> | undefined, key: string): T | undefined => (map && Object.hasOwn(map, key) ? map[key] : undefined);
	return {
		name: (path) => {
			asked?.names.push(path.join('.'));
			return own(r?.names, path.join('.')) as ExprValue;
		},
		call: (name, args) => {
			asked?.calls.push(`${name}(${JSON.stringify(args).slice(1, -1)})`);
			return own(r?.calls, `${name}(${JSON.stringify(args).slice(1, -1)})`) as ExprValue;
		},
		visit: (index) => {
			asked?.visits.push(index);
			return own(r?.visits, String(index)) ?? 0;
		},
		seed: r?.seed,
		language: r?.language
	};
};

test('core parseText / parseExpression replay every vector', () => {
	for (const c of v.parseExpression) assert.deepEqual({ expr: parseExpression(c.source).expr ?? null, problems: parseExpression(c.source).problems }, c.expect, JSON.stringify(c));
	for (const c of v.parseText) assert.deepEqual(parseText(c.text), c.expect, JSON.stringify(c));
});

test('core analyseText / analyseExpression replay every vector', () => {
	for (const c of v.analyseText) assert.deepEqual(analyseText(c.text, c.options), c.expect, c.text);
	for (const c of v.analyseExpression) assert.deepEqual(analyseExpression(c.source, c.options), c.expect, c.source);
});

test('core evaluateText / evaluateExpression replay every vector through the requests loop', () => {
	for (const c of v.evaluateText) assert.deepEqual(evaluateText(c.text, resolverOf(c.resolver)), c.expect, JSON.stringify(c));
	for (const c of v.evaluateExpression) {
		const { value, problems } = evaluateExpression(c.source, resolverOf(c.resolver));
		assert.equal(value === undefined, c.expect.missing === true, JSON.stringify(c));
		if (value !== undefined) assert.deepEqual(value, c.expect.value, JSON.stringify(c));
		assert.deepEqual(problems, c.expect.problems, JSON.stringify(c));
	}
});

test('the requests loop asks each lookup once and matches the TS evaluator on a live resolver', () => {
	const text = '{coins > 1: {count("ev")} events, {map.total} places|Hi {reader.name}} {&a|b|c} {clock(330)}';
	const base = {
		names: { coins: 5, 'map.total': 12, 'reader.name': 'Mia' },
		calls: { 'count("ev")': 3 },
		visits: { '0': 7 },
		seed: 'reader-1:doc',
		language: 'en'
	};
	const asked = { names: [] as string[], calls: [] as string[], visits: [] as number[] };
	const got = evaluateText(text, resolverOf(base, asked));
	const expected = tsEvaluateText(text, resolverOf(base));
	assert.deepEqual(got, expected);
	assert.equal(new Set(asked.names).size, asked.names.length, 'no name is asked twice');
	assert.equal(new Set(asked.calls).size, asked.calls.length, 'no call is asked twice');
	// a resolver that has no answer still settles (answered as missing on the next round)
	const missing = evaluateExpression('{unknown_var * 2 + has("x")}', resolverOf({ names: {}, calls: {}, seed: 's' }));
	assert.deepEqual(missing, tsEvaluateExpression('{unknown_var * 2 + has("x")}', resolverOf({ names: {}, calls: {}, seed: 's' })));
});

test('#1172: an `and` chain answers however many names it has – 16 and 30', () => {
	for (const count of [16, 30]) {
		const names = Object.fromEntries(Array.from({ length: count }, (_, i) => [`v${i}`, true]));
		const condition = Array.from({ length: count }, (_, i) => `v${i}`).join(' and ');
		const resolver = resolverOf({ names, seed: 's' });
		assert.deepEqual(evaluateExpression(condition, resolver), tsEvaluateExpression(condition, resolverOf({ names, seed: 's' })), `evaluateExpression with ${count} names`);
		const text = `{${condition}: yes|no}`;
		assert.deepEqual(evaluateText(text, resolver), tsEvaluateText(text, resolverOf({ names, seed: 's' })), `evaluateText with ${count} names`);
		assert.equal(evaluateText(text, resolver).text, 'yes');
	}
});

test('showValue / isTruthy / the registry on the core', () => {
	for (const c of v.showValue) assert.equal(showValue(c.missing ? undefined : c.value), c.expect, JSON.stringify(c));
	assert.deepEqual([0, '', false, undefined, 'x', 2, true].map(isTruthy), [false, false, false, false, true, true, true]);
	const names = exprFunctions().map((f) => f.name);
	assert.ok(names.includes('random') && names.includes('clock') && names.includes('count'), JSON.stringify(names));
	assert.ok(exprNamespaces().length > 0 && exprNamespaces().every((ns) => ns.name && ns.members), 'namespaces with members');
});

test('the flow-index helpers and toonFacts / deadThings on the core match the TS twins', () => {
	const groups = [
		{ id: 'a', events: [{ type: 'label', params: { name: 'start' } }, { type: 'setVariable', params: { variable: 'coins', value: 3 } }, { type: 'showMessage', params: { text: 'take {coins} coins' } }], slices: [{ text: 'welcome {reader.name}' }] },
		{ id: 'b', renderer: { type: 'horizontal', params: { endless: true } }, events: [{ type: 'divert', params: { to: 'start' } }], slices: [] }
	];
	const chapters = [{ number: 1, groups }];
	const index = {
		variables: { 'catpope/x': { set: ['other'], read: ['catpope'] }, 'catpope/y': { set: ['catpope'], read: ['other'] } },
		edges: [
			{ source: { toon: 'other' }, target: { type: 'chapter', toon: 'catpope', value: 1, label: 'dock' } },
			{ source: { toon: 'catpope' }, target: { type: 'chapter', toon: 'catpope', value: 2 } },
			{ source: { toon: 'other' }, target: { type: 'chapter', toon: 'catpope', value: 3, anyOf: ['dock', 'cave'] } }
		]
	};
	assert.equal(coreGroupLayout(groups[0]), groupLayout(groups[0]));
	assert.equal(coreGroupLayout(groups[1]), groupLayout(groups[1]));
	assert.deepEqual(coreRendererOf('vertical'), rendererOf('vertical'));
	assert.deepEqual(coreRendererOf('strip'), rendererOf('strip'));
	assert.deepEqual(coreRendererOf('endless'), rendererOf('endless'));
	assert.deepEqual(coreVariablesElsewhere(index, 'catpope'), variablesElsewhere(index, 'catpope'));
	assert.deepEqual(coreIncomingJumps(index, 'catpope'), incomingJumps(index, 'catpope'));
	const docs = [{ type: 'setVariable', params: { variable: 'coins', value: 1 } }, { type: 'chapter', value: 2, label: 'dock' }, 'text {coins}'];
	for (const options of [{}, { toon: 'catpope' }, { toon: 'catpope', incoming: ['entry'], elsewhere: { sets: ['else/x'], reads: ['else/y'] } }]) {
		const got = coreToonFacts(docs, options);
		const expected = toonFacts(docs, options);
		assert.deepEqual({ ...got, variables: [...got.variables], labels: [...got.labels], ...(got.reads ? { reads: [...got.reads] } : {}) }, { ...expected, variables: [...expected.variables], labels: [...expected.labels], ...(expected.reads ? { reads: [...expected.reads] } : {}) }, JSON.stringify(options));
	}
	for (const facts of [undefined, coreToonFacts(docs, { toon: 'catpope' })]) {
		assert.deepEqual(coreDeadThings(chapters, facts), deadThings(chapters, facts), JSON.stringify(facts));
	}
});
