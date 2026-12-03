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

test("a spore's menu goes to the panel, not the scope", () => {
	const entered: string[] = [];
	const menus: string[] = [];
	const menu = { kind: 'menu', spore: 'sandbox', at: [4, 8], actions: [{ id: 'step-in', label: 'Step in', enabled: true }] } as const;
	dispatchSporeGesture({ enter: (address) => entered.push(address) }, { ...menu, at: [4, 8], actions: [...menu.actions] }, { menu: (request) => menus.push(request.spore) });
	assert.deepEqual(menus, ['sandbox']);
	assert.deepEqual(entered, []);
	assert.doesNotThrow(() => dispatchSporeGesture(null, { ...menu, at: [4, 8], actions: [] }));
});

test('an unfold and a refusal go to the panel, not the scope', () => {
	const entered: string[] = [];
	const unfolded: [string, string][] = [];
	const said: string[] = [];
	const host = { unfold: (spore: string, address: string) => unfolded.push([spore, address]), refused: (text: string) => said.push(text) };
	const offer = { enter: (address: string) => entered.push(address) };
	dispatchSporeGesture(offer, { kind: 'unfold', spore: 'sandbox', address: 'toon:sandbox' }, host);
	dispatchSporeGesture(offer, { kind: 'refused', spore: 'sandbox/s1', text: 'Unfolded here to look at' }, host);
	assert.deepEqual(unfolded, [['sandbox', 'toon:sandbox']]);
	assert.deepEqual(said, ['Unfolded here to look at']);
	assert.deepEqual(entered, []);
	assert.doesNotThrow(() => dispatchSporeGesture(offer, { kind: 'unfold', spore: 'x', address: 'y' }));
});
