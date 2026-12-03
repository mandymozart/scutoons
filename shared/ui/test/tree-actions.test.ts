import assert from 'node:assert/strict';
import { test } from 'node:test';
import { treeShortcut } from '../src/editor/tree-actions.ts';

const plain = { altKey: false, ctrlKey: false, metaKey: false, shiftKey: false };

test('focused tree keys distinguish commands from navigation and modified editing keys', () => {
	for (const [key, action] of [['Insert', 'add'], ['Backspace', 'remove'], ['Delete', 'remove']]) {
		assert.equal(treeShortcut({ ...plain, key }), action);
		assert.equal(treeShortcut({ ...plain, key, shiftKey: true }), undefined);
		assert.equal(treeShortcut({ ...plain, key, ctrlKey: true }), undefined);
	}
	for (const [key, action] of [['d', 'duplicate'], ['g', 'group']]) {
		assert.equal(treeShortcut({ ...plain, key }), undefined);
		assert.equal(treeShortcut({ ...plain, key, ctrlKey: true }), action);
		assert.equal(treeShortcut({ ...plain, key, metaKey: true }), action);
		assert.equal(treeShortcut({ ...plain, key, ctrlKey: true, altKey: true }), undefined);
	}
	assert.equal(treeShortcut({ ...plain, key: 'ArrowDown', altKey: true }), undefined);
	assert.equal(treeShortcut({ ...plain, key: 'Tab', shiftKey: true }), undefined);
});
