// kit-text-box-samples.ts: the /kit page's text box rows cover every look the model has (a new one shows up as a missing row)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DIALOG_FITS, DIALOG_SHAPES, DIALOG_TAILS, DIALOG_VARIANTS, TAIL_KINDS, isGradient } from '@scutoons/content';
import { TEXT_PRESETS } from '../src/lib/editor/text-presets.ts';
import { textBoxRows } from '../src/lib/components/page/kit-text-box-samples.ts';

const rows = textBoxRows((id) => `sample ${id}`, 'Where are you going?');
const dialogs = rows.map((r) => r.dialog);

test('one row per preset, with the preset’s own look and words', () => {
	for (const preset of TEXT_PRESETS) {
		const row = rows.find((r) => r.id === preset.id);
		assert.ok(row, preset.id);
		assert.equal(row.group, 'preset');
		assert.equal(row.dialog.text, `sample ${preset.id}`);
		assert.equal(row.dialog.variant, preset.style.variant);
	}
});

test('every variant, shape, fixed tail, free tail kind and fit has a row', () => {
	for (const v of DIALOG_VARIANTS) assert.ok(dialogs.some((d) => (d.variant ?? 'bubble') === v), v);
	for (const s of DIALOG_SHAPES) assert.ok(dialogs.some((d) => d.shape === s), s);
	for (const t of DIALOG_TAILS) assert.ok(dialogs.some((d) => d.tail === t), t);
	for (const k of TAIL_KINDS) assert.ok(dialogs.some((d) => typeof d.tail === 'object' && d.tail.kind === k), k);
	for (const f of DIALOG_FITS) assert.ok(dialogs.some((d) => d.fit === f), f);
});

test('both fonts, frame on and off, outline, gradients, rotation, scale and the three lines', () => {
	assert.ok(dialogs.some((d) => d.font === 'lettering') && dialogs.some((d) => d.font === 'mono'));
	assert.ok(dialogs.some((d) => d.frame === true) && dialogs.some((d) => d.frame === false));
	assert.ok(dialogs.some((d) => typeof d.stroke === 'string'));
	assert.ok(dialogs.some((d) => isGradient(d.color)) && dialogs.some((d) => isGradient(d.stroke)));
	assert.ok(dialogs.some((d) => d.rotation) && dialogs.some((d) => d.scale && d.scale !== 1));
	assert.deepEqual(
		rows.filter((r) => r.group === 'line').map((r) => r.lang),
		['de', 'ko', 'de']
	);
});

test('row ids are unique', () => {
	assert.equal(new Set(rows.map((r) => r.id)).size, rows.length);
});
