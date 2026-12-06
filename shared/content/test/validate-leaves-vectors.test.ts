// The validator's pure leaf helpers' cases every language runs (server/schema/tables/validate-leaves.vectors.json),
// run here against the real TS functions – the same cases deck-story's `validate` tests run on the Rust port (#1168).
// `{"undefined": true}` marks an absent (JS undefined) input; the expectations were produced by these functions
// (scripts/gen-validate-leaves-vectors.ts), so a drift in either language fails.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { parseEntityKey } from '../src/entities.ts';
import { isAnchor, anchorFactors, anchoredRect } from '../src/anchor.ts';
import { isDialogFit, dialogFit } from '../src/dialog-fit.ts';
import { isFreeTail } from '../src/dialog-tail.ts';
import { parseFrameRatio, isFrameRatioAllowed, frameSliceSize, DEFAULT_SLICE } from '../src/content.ts';
import { mediaLocaleSegment, mediaPathsWithLocale, mediaLocaleMessage } from '../src/media.ts';
import { isMediaQuality } from '../src/media-quality.ts';
import { intervalMinutes, isTimedInterval, repeatOf, repeatProblem } from '../src/recurrence.ts';
import { placementRespawnProblem } from '../src/respawn.ts';
import { resolveCharacterId } from '../src/characters.ts';
import { textOf } from '../src/validate.ts';

const table = (name: string) => JSON.parse(readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), '../../../server/schema/tables', name), 'utf8'));
const v = table('validate-leaves.vectors.json');
const input = (c: { value?: unknown; undefined?: boolean }) => (c.undefined ? undefined : c.value);

test('textOf', () => {
	for (const c of v.textOf) assert.equal(textOf(input(c)), c.expect, JSON.stringify(c));
});
test('the EVENT_ID check', () => {
	const EVENT_ID = /^[A-Za-z0-9_-]{1,64}$/;
	for (const c of v.eventId) assert.equal(typeof input(c) === 'string' && EVENT_ID.test(input(c)), c.expect, JSON.stringify(c));
});
test('the DATE check', () => {
	const DATE = /^\d{4}-\d{2}-\d{2}$/;
	for (const c of v.date) assert.equal(typeof input(c) === 'string' && DATE.test(input(c)), c.expect, JSON.stringify(c));
});
test('intervalMinutes / isTimedInterval', () => {
	for (const c of v.intervalMinutes) assert.equal(intervalMinutes(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.isTimedInterval) assert.equal(isTimedInterval(input(c)), c.expect, JSON.stringify(c));
});
test('repeatOf / repeatProblem', () => {
	for (const c of v.repeat) {
		assert.equal(repeatProblem(input(c)), c.expect.problem, `problem ${JSON.stringify(c)}`);
		assert.deepEqual(repeatOf(input(c)), c.expect.repeat, `repeat ${JSON.stringify(c)}`);
	}
});
test('parseEntityKey', () => {
	for (const c of v.parseEntityKey) assert.deepEqual(parseEntityKey(input(c)), c.expect, JSON.stringify(c));
});
test('isAnchor / anchorFactors / anchoredRect', () => {
	for (const c of v.isAnchor) assert.equal(isAnchor(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.anchorFactors) assert.deepEqual(anchorFactors(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.anchoredRect) assert.deepEqual(anchoredRect(c.rect, c.anchor ?? undefined, c.height), c.expect, JSON.stringify(c));
});
test('isDialogFit / dialogFit', () => {
	for (const c of v.isDialogFit) assert.equal(isDialogFit(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.dialogFit) assert.equal(dialogFit(input(c)), c.expect, JSON.stringify(c));
});
test('isFreeTail', () => {
	for (const c of v.isFreeTail) assert.equal(isFreeTail(input(c)), c.expect, JSON.stringify(c));
});
test('parseFrameRatio / isFrameRatioAllowed / frameSliceSize', () => {
	for (const c of v.parseFrameRatio) assert.deepEqual(parseFrameRatio(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.isFrameRatioAllowed) assert.equal(isFrameRatioAllowed(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.frameSliceSize) assert.deepEqual(frameSliceSize(c.ratio, c.width ?? DEFAULT_SLICE.width), c.expect, JSON.stringify(c));
});
test('mediaLocaleSegment / mediaPathsWithLocale / mediaLocaleMessage', () => {
	for (const c of v.mediaLocaleSegment) assert.equal(mediaLocaleSegment(input(c)), c.expect, JSON.stringify(c));
	for (const c of v.mediaPathsWithLocale) assert.deepEqual(mediaPathsWithLocale(c.data), c.expect, JSON.stringify(c));
	for (const c of v.mediaLocaleMessage) assert.equal(mediaLocaleMessage(c.value, c.locale), c.expect, JSON.stringify(c));
});
test('isMediaQuality', () => {
	for (const c of v.isMediaQuality) assert.equal(isMediaQuality(input(c)), c.expect, JSON.stringify(c));
});
test('placementRespawnProblem', () => {
	for (const c of v.placementRespawnProblem) assert.equal(placementRespawnProblem(c.undefined ? undefined : c.choice, c.ruleUndefined ? undefined : (c.rule ?? null)), c.expect, JSON.stringify(c));
});
test('resolveCharacterId', () => {
	for (const c of v.resolveCharacterId) assert.deepEqual(resolveCharacterId(c.id, c.persona), c.expect, JSON.stringify(c));
});
