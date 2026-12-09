import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { loadContentCore } from '../../live-deck/src/content-core.ts';
import { chapterFlow as coreFlow, groupFlow as coreGroupFlow, sliceFlow as coreSliceFlow, toonFlow as coreToonFlow, universeFlow as coreUniverseFlow, chapterReach, toonFacts } from '../src/core-getters.ts';
import type { FlowOptions } from '../src/flow-types.ts';
import { stuckPoints, stuckMessage } from '../src/stuck.ts';
import { kanonProblems } from '../src/kanon.ts';
import { collageProblems } from '../src/collage.ts';
import { personaModelSource, type RegistryCharacter } from '../src/characters.ts';
import { core, installCore } from '../src/core.ts';

await loadContentCore({ bytes: readFileSync(new URL('../../live-deck/wasm/space_web_bg.wasm', import.meta.url)) });

const vectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/flow.vectors.json', import.meta.url), 'utf8'));
const reachVectors = JSON.parse(readFileSync(new URL('../../../server/schema/tables/reach.vectors.json', import.meta.url), 'utf8'));
const leaves = JSON.parse(readFileSync(new URL('../../../server/schema/tables/validate-leaves.vectors.json', import.meta.url), 'utf8'));

test('installed core leaf adapters replay the shared Rust validation vectors', () => {
	for (const c of leaves.stuck) {
		assert.deepEqual(stuckPoints(c.groups).map((p) => ({ ...p, message: stuckMessage(p) })), c.expect);
	}
	for (const c of leaves.kanonProblems) assert.deepEqual(kanonProblems(c.text, c.role), c.expect);
	for (const c of leaves.collageProblems) {
		const got: { level: string; path: (string | number)[]; message: string }[] = [];
		collageProblems(c.pieces, c.host, (level, path, message) => got.push({ level, path, message }), c.presets);
		assert.deepEqual(got, c.expect);
	}
});

test('collage adapter preserves absent pieces and the optional preset-list boundary', () => {
	const collect = (pieces: unknown, presets?: []) => {
		const got: unknown[] = [];
		collageProblems(pieces, 'slice', (level, path, message) => got.push({ level, path, message }), presets);
		return got;
	};
	assert.deepEqual(collect(undefined), []);
	assert.deepEqual(collect(null), [{ level: 'error', path: [], message: 'pieces must be a list' }]);
	const pieces = [{ id: 'p', src: 'p.svg', ratio: 1, rect: { x: 0, y: 0, width: 10 }, preset: 'custom' }];
	assert.deepEqual(collect(pieces), []);
	assert.deepEqual(collect(pieces, []), [{ level: 'warning', path: [0, 'preset'], message: 'unknown preset "custom" – the piece is drawn without it' }]);
});

test('leaf adapters return the installed core answer without local validation', () => {
	const original = core();
	const point = { path: ['core'], code: 'all-choices-hidden', choices: [] };
	const warning = { line: 42, message: 'core owns this' };
	const problem = { level: 'warning', path: ['core'], message: 'core owns this' };
	const calls: unknown[] = [];
	installCore({ ...original,
		validate_stuck_points: (groups) => { calls.push(JSON.parse(groups)); return JSON.stringify([point]); },
		validate_kanon_problems: (text, role) => { calls.push([text, role]); return JSON.stringify([warning]); },
		validate_collage_problems: (request) => { calls.push(JSON.parse(request)); return JSON.stringify([problem]); }
	});
	try {
		assert.deepEqual(stuckPoints([]), [point]);
		assert.deepEqual(kanonProblems('', 'character'), [warning]);
		const got: unknown[] = [];
		collageProblems(undefined, 'score', (level, path, message) => got.push({ level, path, message }));
		assert.deepEqual(got, [problem]);
		assert.deepEqual(calls, [[], ['', 'character'], { host: 'score' }]);
	} finally {
		installCore(original);
	}
});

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

test('personaModelSource asks the core for the mannequin of a body preset (#1222)', () => {
	// the one table is the core's (deck-space cast::Body::mannequin): every preset answers its CDN file, the default
	// two legs for none and for an unknown word – the same resolve scene-content answers
	assert.equal(core().persona_mannequin('two-legs'), 'scutoons/3d/mannequin.glb');
	assert.equal(core().persona_mannequin('more-legs'), 'scutoons/3d/mannequin-more-legs.glb');
	assert.equal(core().persona_mannequin('wings'), 'scutoons/3d/mannequin-wings.glb');
	assert.equal(core().persona_mannequin(''), 'scutoons/3d/mannequin.glb');
	assert.equal(core().persona_mannequin('tails'), 'scutoons/3d/mannequin.glb');
	// the preview's source reads it: the look's model, else the persona's, else the core's mannequin of the preset
	const figure = (persona: { body?: 'more-legs' | 'wings'; model?: string }): RegistryCharacter => ({
		id: 'figure',
		name: {},
		color: '',
		personas: [{ id: 'regular', looks: [{ id: 'default', default: true, images: {} }], ...persona }]
	});
	assert.deepEqual(personaModelSource(figure({})), { path: 'scutoons/3d/mannequin.glb', fallback: true });
	assert.deepEqual(personaModelSource(figure({ body: 'more-legs' })), { path: 'scutoons/3d/mannequin-more-legs.glb', fallback: true });
	assert.deepEqual(personaModelSource(figure({ body: 'wings' })), { path: 'scutoons/3d/mannequin-wings.glb', fallback: true });
	assert.deepEqual(personaModelSource(figure({ model: 'characters/figure/figure-regular.glb' })), { path: 'characters/figure/figure-regular.glb', fallback: false });
	assert.deepEqual(personaModelSource(null), { path: '', fallback: false });
});
