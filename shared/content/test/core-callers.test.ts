import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { loadContentCore } from '../../live-deck/src/content-core.ts';
import { chapterFlow as coreFlow } from '../src/core-getters.ts';
import { chapterFlow, type FlowOptions } from '../src/flow.ts';
import { chapterReach, toonFacts } from '../src/reach.ts';

await loadContentCore({ bytes: readFileSync(new URL('../../live-deck/wasm/space_web_bg.wasm', import.meta.url)) });

const vectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/flow.vectors.json', import.meta.url), 'utf8'));
const reachVectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/reach.vectors.json', import.meta.url), 'utf8'));

test('installed core chapterFlow replays every frozen flow vector', () => {
	for (const c of vectors.chapterFlow) assert.deepEqual(coreFlow(c.groups, c.options), c.expect, c.name);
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
