import assert from 'node:assert/strict';
import { test } from 'node:test';
import { menuDwell } from '../src/editor/menu-dwell.ts';

test('a brief pass or explicit cancellation leaves no pending submenu', ({ mock }) => {
	mock.timers.enable({ apis: ['setTimeout'] });
	const events: string[] = [];
	const dwell = menuDwell<string>((id) => events.push(id), () => events.push('close'));

	dwell.enter('views');
	mock.timers.tick(100);
	dwell.cancel();
	mock.timers.tick(300);
	assert.deepEqual(events, []);

	dwell.enter('views');
	mock.timers.tick(149);
	assert.deepEqual(events, []);
	mock.timers.tick(1);
	assert.deepEqual(events, ['views']);
});

test('crossing cancels dismissal and a sibling replaces pending work', ({ mock }) => {
	mock.timers.enable({ apis: ['setTimeout'] });
	const events: string[] = [];
	const dwell = menuDwell<string>((id) => events.push(id), () => events.push('close'));

	dwell.leave();
	mock.timers.tick(200);
	dwell.cancel();
	mock.timers.tick(100);
	assert.deepEqual(events, []);

	dwell.enter('help');
	mock.timers.tick(100);
	dwell.enter('go');
	mock.timers.tick(149);
	assert.deepEqual(events, []);
	mock.timers.tick(1);
	dwell.leave();
	mock.timers.tick(249);
	assert.deepEqual(events, ['go']);
	mock.timers.tick(1);
	assert.deepEqual(events, ['go', 'close']);
});
