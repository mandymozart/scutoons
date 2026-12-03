import assert from 'node:assert/strict';
import { test } from 'node:test';
import { GEN_SPORES } from '../src/lib/editor/spores.ts';
import { generateWeave } from '../src/lib/spores/generate.ts';

test('the generators expose their inputs and a typed output in the creator weave', () => {
	const w = generateWeave({ title: 'Generate', name: (value) => value, format: (value) => value });
	assert.deepEqual(w.spores.map((spore) => spore.id), GEN_SPORES.map((kind) => kind.id));
	for (const spore of w.spores) {
		const kind = GEN_SPORES.find((k) => k.id === spore.id)!;
		assert.equal(spore.driver, 'server');
		assert.deepEqual(spore.ports.filter((port) => port.dir === 'in').map((port) => port.id), kind.inputs);
		assert.deepEqual(spore.ports.filter((port) => port.dir === 'out'), [{ id: 'out', label: kind.output, signal: 'asset', dir: 'out' }]);
	}
	assert.deepEqual(w.threads, []);
});
