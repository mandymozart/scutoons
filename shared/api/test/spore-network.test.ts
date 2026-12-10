// The shared weaves (server/schema/api/spore-network.vectors.json) as the TS types read them; the Rust side round-trips the same file.
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { Gesture, Weave } from '../src/spore-network.ts';

const file = JSON.parse(readFileSync(new URL('../../../server/schema/api/spore-network.vectors.json', import.meta.url), 'utf8')) as { weaves: Weave[]; gestures: Gesture[] };

test('every scope the projectors have so far has a weave', () => {
	assert.deepEqual([...new Set(file.weaves.map((w) => w.scope))], ['story', 'rig', 'network', 'xr']);
});

test('every thread joins ports that exist, out to in, with the thread’s signal (a far end takes any)', () => {
	for (const weave of file.weaves) {
		const port = (spore: string, id: string) => weave.spores.find((s) => s.id === spore)?.ports.find((p) => p.id === id);
		for (const t of weave.threads) {
			const from = port(t.from.spore, t.from.port), to = port(t.to.spore, t.to.port);
			assert.ok(from && to, `${weave.context} ${t.id}: an end is missing`);
			assert.equal(from.dir, 'out', `${weave.context} ${t.id}`);
			assert.equal(to.dir, 'in', `${weave.context} ${t.id}`);
			for (const p of [from, to]) assert.ok(p.signal === t.signal || p.signal === 'far', `${weave.context} ${t.id}: ${p.signal} ≠ ${t.signal}`);
		}
	}
});

test('every stub names a thread of its weave, and the levels end at the context', () => {
	for (const weave of file.weaves) {
		for (const s of weave.stubs) assert.ok(weave.threads.some((t) => t.id === s.thread), `${weave.context}: stub ${s.thread}`);
		assert.equal(weave.levels.at(-1)?.address, weave.context);
	}
});

test('every kind the canvas widget hands its host has a gesture (#1210)', () => {
	const kinds = new Set(file.gestures.map((g) => g.kind));
	for (const kind of [
		'level', 'openEditor', 'enter', 'follow', 'set', 'fire', 'fold', 'group', 'note', 'renameGroup',
		'recolourGroup', 'foldGroup', 'editNote', 'takePort', 'takeSpore', 'unfold', 'refused', 'menu',
		'addMenu', 'add_spore', 'weave', 'cut', 'reconnect', 'result_edit', 'text'
	]) {
		assert.ok(kinds.has(kind as Gesture['kind']), `no vector for '${kind}'`);
	}
});
