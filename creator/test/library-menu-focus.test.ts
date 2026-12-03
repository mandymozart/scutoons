import assert from 'node:assert/strict';
import { test } from 'node:test';
import { originScrollOffset } from '../src/lib/editor/library-menu-focus.ts';

const pane = { top: 375, bottom: 750 };
const head = { top: 375, bottom: 525 };
const visible = { top: 590, bottom: 620 };

test('leave a reachable origin in place above Details', () => {
	assert.equal(originScrollOffset(visible, pane, head, 640, true), 0);
});

test('expose an origin clipped above the pane even when Details leaves no room', () => {
	const row = { top: 301, bottom: 331 };
	const offset = originScrollOffset(row, pane, head, 425, false);
	assert.ok(row.top - offset >= head.bottom && row.bottom - offset <= pane.bottom);
});

test('recover an origin below the pane in the space above a viable drawer', () => {
	const trigger = { top: 761, bottom: 782 };
	const offset = originScrollOffset(trigger, pane, head, 640, false);
	assert.ok(trigger.top - offset >= head.bottom && trigger.bottom - offset <= 640);
});

test('move a partly clipped or covered origin away from the pane edge', () => {
	assert.ok(originScrollOffset({ top: 735, bottom: 765 }, pane, head, pane.bottom, true) > 0);
	assert.ok(originScrollOffset({ top: 718, bottom: 748 }, pane, head, pane.bottom, false) > 0);
});
