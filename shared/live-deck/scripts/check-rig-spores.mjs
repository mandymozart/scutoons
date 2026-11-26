// Run after the production space-web build. These calls execute the exported Rust ops in WebAssembly.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { initSync, core_rig, rig_spores, rig_spores_edit } from '../wasm/space_web.js';

initSync({ module: readFileSync(new URL('../wasm/space_web_bg.wasm', import.meta.url)) });

const context = 'drone';
const bundle = JSON.parse(core_rig('character.catpope'));
const project = (source) => JSON.parse(rig_spores(JSON.stringify(source), context));
const edit = (source, operation) => JSON.parse(rig_spores_edit(JSON.stringify(source), context, JSON.stringify(operation)));
function replace(source, change) {
	assert.equal(change.key, 'instrument:drone');
	return { ...source, instrument: source.instrument.map((doc) => doc.id === change.content.id ? change.content : doc) };
}
const original = project(bundle);
const from = { spore: 'fifth', port: 'out' };
const to = { spore: 'mix', port: 'in1' };
const connected = replace(bundle, edit(bundle, { kind: 'weave', from, to }));
const added = project(connected).threads.filter((thread) => thread.to.spore === 'mix' && thread.to.port === 'in1');
assert.equal(added.length, 2);
const expected = added.find((thread) => thread.from.spore === 'fifth');
assert.ok(expected);
assert.deepEqual(project(replace(connected, edit(connected, { kind: 'cut', expected }))), original);
const moved = replace(connected, edit(connected, { kind: 'reconnect', expected, to: { spore: 'mix', port: 'in3' } }));
assert.ok(project(moved).threads.some((thread) => thread.from.spore === 'fifth' && thread.to.port === 'in3'));
assert.throws(() => edit(moved, { kind: 'cut', expected }), /changed|no longer/);
console.log('WASM rig Spores connect, exact cut, reconnect and stale refusal passed.');
