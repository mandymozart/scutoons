// Run after the production space-web build. These calls execute the exported Rust ops in WebAssembly.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { initSync, core_rig, rig_spores, rig_spores_edit, rig_spores_wire_options } from '../wasm/space_web.js';

initSync({ module: readFileSync(new URL('../wasm/space_web_bg.wasm', import.meta.url)) });

const context = 'drone';
const bundle = JSON.parse(core_rig('character.catpope'));
const source = JSON.stringify(bundle);
for (const [locale, scene, rig, warning] of [
    ['en', 'scene', 'rig', 'The incoming audio bus is unknown.'],
    ['de', 'Szene', 'Rig', 'Der eingehende Audiobus ist unbekannt.'],
]) {
    for (const [level, label] of [['', scene], ['mix1', rig]]) {
        const weave = JSON.parse(rig_spores(source, level, locale));
        assert.ok(weave.stubs.some(stub => stub.side === 'out' && stub.signal === 'audio' && stub.bus?.label === label));
    }
    const fft = JSON.parse(rig_spores(source, 'fft', locale));
    const input = fft.stubs.find(stub => stub.side === 'in' && stub.signal === 'audio');
    assert.ok(fft.problems.some(problem => problem.at === input.thread && problem.severity === 'warning' && problem.text === warning));
}
console.log('WASM rig Spores bus labels and incoming-audio warning passed in English and German.');

const project = (source) => JSON.parse(rig_spores(JSON.stringify(source), context));
const edit = (source, operation) => JSON.parse(rig_spores_edit(JSON.stringify(source), context, JSON.stringify(operation)));
function replace(source, change) {
	assert.equal(change.key, 'instrument:drone');
	return { ...source, instrument: source.instrument.map((doc) => doc.id === change.content.id ? change.content : doc) };
}
const original = project(bundle);
const from = { spore: 'fifth', port: 'out' };
const to = { spore: 'mix', port: 'in1' };
const options = (query) => JSON.parse(rig_spores_wire_options(source, context, JSON.stringify(query), 'en'));
const wrong = { spore: 'mix', port: 'gain1' };
assert.deepEqual(options({ kind: 'preview', from, targets: [to, wrong] }), [
    null, 'This outlet carries audio. The inlet takes control.',
]);
assert.deepEqual(options({ kind: 'preview', from: { spore: 'mix', port: 'out' }, targets: [to] }), [
    'This wire would close a loop on this canvas.',
]);
const mixer = options({ kind: 'candidates' }).find((candidate) => candidate.id === 'mixer');
assert.ok(mixer.items.some((item) => item.id === 'in1' && item.dir === 'in' && item.signal === 'audio'));
const insertion = { kind: 'add_spore', spore_kind: 'mixer', wire: { from, inlet: 'in1' } };
const inserted = project(replace(bundle, edit(bundle, insertion)));
const newSpore = inserted.spores.find((spore) => !original.spores.some((before) => before.id === spore.id));
assert.ok(newSpore && inserted.threads.some((wire) => wire.from.spore === 'fifth' && wire.to.spore === newSpore.id && wire.to.port === 'in1'));
assert.throws(() => edit(bundle, { ...insertion, wire: { from, inlet: 'gain1' } }), /takes control/);
const plain = project(replace(bundle, edit(bundle, { kind: 'add_spore', spore_kind: 'mixer' })));
assert.equal(plain.spores.length, original.spores.length + 1);
assert.deepEqual(plain.threads, original.threads);
console.log('WASM rig Spores previews, registered choices and atomic insertions passed.');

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

const update = (operation, at) => {
    const change = JSON.parse(rig_spores_edit(JSON.stringify(bundle), at, JSON.stringify(operation)));
    const [kind] = change.key.split(':');
    const next = kind === 'rig' ? { ...bundle, rig: change.content } :
        { ...bundle, [kind]: bundle[kind].map(doc => doc.id === change.content.id ? change.content : doc) };
    return JSON.parse(rig_spores(JSON.stringify(next), at));
};
const native = execFileSync('cargo', ['run', '--quiet', '-p', 'deck-space', '--example', 'spore-parity'], {
    cwd: new URL('../../../deck/', import.meta.url), encoding: 'utf8',
});
assert.deepEqual([
    project(connected), project(replace(connected, edit(connected, { kind: 'cut', expected }))),
    update({ kind: 'set', spore: 'voice', item: 'voice.index', value: 4 }, ''),
    update({ kind: 'group', spores: ['drone', 'fifth'] }, context),
], JSON.parse(native));
console.log('Native/WASM projections match after connect, cut, set and group.');
