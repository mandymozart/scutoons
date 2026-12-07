import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { loadContentCore } from '../../live-deck/src/content-core.ts';
import { chapterFlow as coreFlow, groupFlow as coreGroupFlow, sliceFlow as coreSliceFlow, toonFlow as coreToonFlow, universeFlow as coreUniverseFlow, chapterReach, toonFacts } from '../src/core-getters.ts';
import type { FlowOptions } from '../src/flow-types.ts';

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

test('flow adapters apply the localized callbacks on this side of the boundary', () => {
    const c = vectors.groupFlow.at(-1);
    const options = { ...c.options, name: (_g: unknown, i: number) => `Group ${i}`, text: (v: unknown) => typeof v === 'string' ? `Localized ${v}` : (v as any)?.en ?? '' };
    // FlowOptions.name renames the group nodes after the getter answers
    const got = coreGroupFlow(c.groups, c.group, options);
    for (const node of got.nodes.filter((n: { kind: string; group?: number }) => n.kind === 'group' && n.group !== undefined)) {
        assert.equal(node.name, `Group ${node.group}`);
    }
    assert.deepEqual(coreGroupFlow(c.groups, c.group, c.options), c.expect, 'without callbacks the frozen vector answers');
});

test('creator reach readout comes through the core graph reach', () => {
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
	const got = coreFlow(groups, options);
	assert.equal(got.nodes.find((n) => n.kind === 'group' && n.group === 0)?.name, '0: a');
	assert.equal(got.edges.find((e) => e.kind === 'choice')?.label, 'Next');
	assert.equal(JSON.stringify(groups), before);
});
