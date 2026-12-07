// The neutral documents' cases every language runs (server/schema/tables/{neutral,neutralize}.vectors.json), run
// here against the real TS functions – the same cases deck-story's tests and the space-web wasm check run.
//   npm test -w @scutoons/content
import './load-core.ts';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import {
	isLocaleValue, previewText, neutralLocales, servedLocale, resolveSlice, resolveGroup, resolveText, toonName
} from '../src/neutral.ts';
import {
	forEachText, neutralizeDocs, neutralizeToon, planConversion, planToonConversion, foldToonName,
	hasLegacyToonName, visibleDifferences
} from '../src/neutralize.ts';
import { hasToonTexts } from '../src/content.ts';

const table = (name: string) => JSON.parse(readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), '../../../server/schema/tables', name), 'utf8'));
const neutral = table('neutral.vectors.json');
const neutralize = table('neutralize.vectors.json');

test('isLocaleValue / resolveText / previewText: blanks, lists, missing, plain values, stored order', () => {
	for (const c of neutral.isLocaleValue) assert.equal(isLocaleValue(c.value), c.expect, JSON.stringify(c));
	for (const c of neutral.resolveText) assert.deepEqual(resolveText(c.value, c.chain) ?? null, c.expect, JSON.stringify(c));
	for (const c of neutral.previewText) assert.equal(previewText(c.value, c.chain), c.expect, JSON.stringify(c));
});

test('neutralLocales / servedLocale: the document\'s own locale order, missing/null/object cases', () => {
	for (const c of neutral.neutralLocales) assert.deepEqual(neutralLocales('chapter', c.doc), c.expect, JSON.stringify(c));
	for (const c of neutral.servedLocale) assert.deepEqual(servedLocale(c.kind, c.doc, c.locale, c.languages), c.expect, JSON.stringify(c));
});

test('resolveSlice / resolveGroup: texts and events in the served locale', () => {
	for (const c of neutral.resolveSlice) assert.deepEqual(resolveSlice(c.doc, c.locale, c.languages), c.expect, JSON.stringify(c));
	for (const c of neutral.resolveGroup) assert.deepEqual(resolveGroup(c.doc, c.locale, c.languages), c.expect, JSON.stringify(c));
});

test('toonName: title → i18n name → id', () => {
	for (const c of neutral.toonName) assert.equal(toonName(c.entry, c.locale), c.expect, JSON.stringify(c));
});

test('forEachText: every locale-map leaf with path, value and kind', () => {
	for (const c of neutralize.forEachText) {
		const seen: object[] = [];
		forEachText(c.kind, c.doc, (path, value, leaf) => seen.push({ path, value: value === undefined ? null : value, leaf }));
		assert.deepEqual(seen, c.expect, JSON.stringify(c));
	}
});

test('neutralizeDocs: chapter and season, structure / text-lost / text-missing / differs / source-missing', () => {
	for (const c of neutralize.neutralizeDocs) {
		if (c.expect === 'throws') assert.throws(() => neutralizeDocs(c.kind, c.docs, c.source), JSON.stringify(c));
		else assert.deepEqual(neutralizeDocs(c.kind, c.docs, c.source), c.expect, JSON.stringify(c));
	}
});

test('neutralizeToon: the settings become the entry\'s locale maps, leftovers reported', () => {
	for (const c of neutralize.neutralizeToon) {
		if (c.expect === 'throws') assert.throws(() => neutralizeToon(c.entry, c.docs, c.source), JSON.stringify(c));
		else assert.deepEqual(neutralizeToon(c.entry, c.docs, c.source), c.expect, JSON.stringify(c));
	}
});

test('planConversion / planToonConversion: published + draft steps, unchanged, name-only folds', () => {
	for (const c of neutralize.planConversion) assert.deepEqual(planConversion(c.input), c.expect, JSON.stringify(c));
	for (const c of neutralize.planToonConversion) assert.deepEqual(planToonConversion(c.input), c.expect, JSON.stringify(c));
});

test('foldToonName / hasLegacyToonName / hasToonTexts / visibleDifferences', () => {
	for (const c of neutralize.foldToonName) assert.deepEqual(foldToonName(c.entry), c.expect, JSON.stringify(c));
	for (const c of neutralize.hasLegacyToonName) assert.equal(hasLegacyToonName(c.entry), c.expect, JSON.stringify(c));
	for (const c of neutralize.hasToonTexts) assert.equal(hasToonTexts(c.entry), c.expect, JSON.stringify(c));
	for (const c of neutralize.visibleDifferences) assert.deepEqual(visibleDifferences(c.report), c.expect, JSON.stringify(c));
});
