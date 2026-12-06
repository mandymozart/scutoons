import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { loadContentCore } from '../../live-deck/src/content-core.ts';
import { chapterFlow as coreFlow, groupFlow as coreGroupFlow, sliceFlow as coreSliceFlow, toonFlow as coreToonFlow, universeFlow as coreUniverseFlow } from '../src/core-getters.ts';
import { chapterFlow, groupFlow, sliceFlow, toonFlow, universeFlow, type FlowOptions } from '../src/flow.ts';
import { chapterReach, toonFacts } from '../src/reach.ts';

await loadContentCore({ bytes: readFileSync(new URL('../../live-deck/wasm/space_web_bg.wasm', import.meta.url)) });

const vectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/flow.vectors.json', import.meta.url), 'utf8'));
const reachVectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/reach.vectors.json', import.meta.url), 'utf8'));

test('installed core chapterFlow replays every frozen flow vector', () => {
	for (const c of vectors.chapterFlow) assert.deepEqual(coreFlow(c.groups, c.options), c.expect, c.name);
});

test('installed core replays detail, toon and universe vectors', () => {
    for (const c of vectors.groupFlow) assert.deepEqual(coreGroupFlow(c.groups, c.group, c.options), c.expect, c.name);
    for (const c of vectors.sliceFlow) assert.deepEqual(coreSliceFlow(c.groups, c.group, c.slice, c.options), c.expect, c.name);
    for (const c of vectors.toonFlow) { const result = coreToonFlow(c.input, c.options); assert.deepEqual({ ...result, reach: [...result.reach] }, c.expect, c.name); }
    for (const c of vectors.universeFlow) assert.deepEqual(coreUniverseFlow(c.input), c.expect, c.name);
});

test('flow adapters preserve localized callbacks and Map reach', () => {
    const c = vectors.groupFlow.at(-1);
    const options = { ...c.options, name: (_g: unknown, i: number) => `Group ${i}`, text: (v: unknown) => typeof v === 'string' ? `Localized ${v}` : (v as any)?.en ?? '' };
    assert.deepEqual(coreGroupFlow(c.groups, c.group, options), groupFlow(c.groups, c.group, options));
    assert.deepEqual(coreSliceFlow(c.groups, c.group, 0, options), sliceFlow(c.groups, c.group, 0, options));
    const input = { ...vectors.toonFlow[0].input, text: options.text };
    const expected = toonFlow(input);
    assert.deepEqual(coreToonFlow(input), expected);
    assert.deepEqual(coreToonFlow(input, { season: 1, reach: expected.reach }), toonFlow(input, { season: 1, reach: expected.reach }));
    const index = vectors.universeFlow[0].input;
    assert.deepEqual(coreUniverseFlow(index, { text: options.text }), universeFlow(index, { text: options.text }));
});

test('creator reach readout uses the core graph reach without losing facts', () => {
	for (const c of reachVectors.chapterReach) {
		const facts = c.facts ? { ...c.facts, variables: new Set<string>(c.facts.variables), labels: new Set<string>(c.facts.labels), ...(c.facts.reads ? { reads: new Set<string>(c.facts.reads) } : {}) } : undefined;
		assert.deepEqual(coreFlow(c.groups, { facts }).reach, chapterReach(c.groups, facts));
	}
});

test('creator chapter flow keeps localized text and group names without changing IDs or input', () => {
	const groups = [{ id: 'a', events: [
		{ type: 'label', params: { name: 'start' } },
		{ type: 'showMessage', params: { text: { de: 'Hallo', en: 'Hello' } } },
		{ type: 'addChoice', params: { label: { de: 'Weiter', en: 'Next' }, to: 'start' } },
		{ type: 'showChoices' }
	], slices: [], continues: true }, { id: 'b', events: [], slices: [] }];
	const before = JSON.stringify(groups);
	const options: FlowOptions = {
		facts: toonFacts([groups], { toon: 'test' }),
		name: (group, index) => `${index}: ${group.id}`,
		text: (value) => typeof value === 'string' ? value : (value as any)?.en ?? ''
	};
	assert.deepEqual(coreFlow(groups, options), chapterFlow(groups, options));
	assert.equal(JSON.stringify(groups), before);
});
