// The XR dialect's getters on the built core replay the shared vectors (server/schema/tables/xr-expr.vectors.json),
// and the copied XR engine's expressions.ts still answers them: neither side can drift alone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { loadContentCore } from '@scutoons/live-deck/content-core';
import * as core from '../src/xr-expressions.ts';
import * as copy from '../../xr-engine/osct/shared/text/expressions.ts';

await loadContentCore({ bytes: readFileSync(new URL('../../live-deck/wasm/space_web_bg.wasm', import.meta.url)) });

const v = JSON.parse(readFileSync(new URL('../../../server/schema/tables/xr-expr.vectors.json', import.meta.url), 'utf8'), (_key, value) =>
	Array.isArray(value?.$repeat) ? value.$repeat.map(([text, times]: [string, number]) => text.repeat(times)).join('') : value
);
const of = (variables: Record<string, unknown>) => (name: string) => (Object.hasOwn(variables, name) ? variables[name] : undefined);
const plain = (r: core.ExpressionResult) => ({ ok: r.ok, value: r.value ?? null, problems: r.problems });

for (const [side, xr] of Object.entries({ core, copy: copy as unknown as typeof core })) {
	test(`${side}: expressions, parsed trees, texts and messages answer the vectors`, () => {
		for (const c of v.expressions) {
			assert.deepEqual(xr.parseExpression(c.source), c.parse, c.source);
			assert.deepEqual(xr.expressionVariables(c.source), c.reads, c.source);
			assert.deepEqual(plain(xr.evaluateExpression(c.source, of(v.variables))), c.evaluate, c.source);
		}
		for (const c of v.trees) {
			assert.deepEqual(plain(xr.evaluateExpression(c.expr, of(v.variables))), c.evaluate, c.source);
			assert.deepEqual(plain(xr.evaluateExpression(c.expr, of(c.other))), c.otherwise, c.source);
		}
		for (const c of v.texts) assert.deepEqual(xr.evaluateText(c.text, of(v.variables)), c.evaluate, c.text.slice(0, 80));
		for (const c of v.showValue) assert.deepEqual([xr.showValue(c.value), xr.isTruthy(c.value)], [c.expect, c.truthy]);
		for (const c of v.messages) assert.equal(xr.exprMessage(c.problem), c.expect);
	});

	test(`${side}: a lookup may throw or answer anything; numbers come through exactly`, () => {
		const broken = () => {
			throw new Error('no');
		};
		assert.deepEqual(plain(xr.evaluateExpression('a == b', broken)).value, true);
		for (const value of [null, undefined, {}, [], 1n, Symbol('x'), () => 1, NaN, Infinity]) assert.equal(xr.evaluateExpression('a', () => value).value, undefined);
		for (const value of [0.1 + 0.2, 1 / 3, 2 / 3, 1 / 7, 4.35 * 100, 1.1 * 1.1, 123456.789 / 7, 5e-324, 1.7976931348623157e308, Math.PI * 1e15, Math.E * 1e-9]) {
			assert.equal(xr.evaluateExpression('a', () => value).value, value);
		}
		assert.equal(xr.evaluateExpression(Array.from({ length: 30 }, (_, i) => `v${i}`).join(' && '), () => true).value, true);
	});
}
