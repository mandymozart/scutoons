import assert from 'node:assert/strict';
import { test } from 'node:test';
import { dispatchSporeGesture, type SporeOp } from '../src/lib/spores/dispatch.ts';

test('each Spores gesture goes to the active scope handler', () => {
	const entered: string[] = [];
	const visited: string[] = [];
	const edited: SporeOp[] = [];
	const offer = {
		enter: (address: string) => entered.push(address),
		level: (address: string) => visited.push(address),
		apply: (op: SporeOp) => edited.push(op)
	};
	const op: SporeOp = { kind: 'set', spore: 'voice', item: 'brightness', value: 0.6 };
	dispatchSporeGesture(offer, { kind: 'enter', address: 'rig:catpope' });
	dispatchSporeGesture(offer, { kind: 'follow', address: 'scene:nave' });
	dispatchSporeGesture(offer, { kind: 'level', address: 'network' });
	dispatchSporeGesture(offer, op);
	assert.deepEqual(entered, ['rig:catpope', 'scene:nave']);
	assert.deepEqual(visited, ['network']);
	assert.deepEqual(edited, [op]);
});

test('a scope with no handlers stays read only', () => {
	assert.doesNotThrow(() => dispatchSporeGesture({}, { kind: 'cut', thread: 'cable' }));
	assert.doesNotThrow(() => dispatchSporeGesture(null, { kind: 'enter', address: 'network' }));
});
