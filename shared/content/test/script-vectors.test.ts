// The screenplay / language cases every language runs (server/schema/tables/{languages,script}.vectors.json), run
// here against the real TS functions – the same cases deck-story's tests and the space-web wasm check run.
import './load-core.ts';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { isLanguage, toonLanguages, withToonLanguages, DEFAULT_SOURCE_LANGUAGE } from '../src/languages.ts';
import { chapterScriptEntities, isScriptKind, scriptOutline } from '../src/script.ts';
import { Language } from '../src/enums.ts';
import { localeChain } from '../src/neutral.ts';

const table = (name: string) => JSON.parse(readFileSync(join(fileURLToPath(new URL('.', import.meta.url)), '../../../server/schema/tables', name), 'utf8'));
const languages = table('languages.vectors.json');
const script = table('script.vectors.json');

test('the Language enum and its default are languages.json\'s (the generated list, unchanged bytes)', () => {
	assert.deepEqual(Object.values(Language), languages.languages);
	assert.equal(DEFAULT_SOURCE_LANGUAGE, languages.default);
});

test('isLanguage: only a content language counts, a region or unknown code stays a stored locale', () => {
	for (const c of languages.isLanguage) assert.equal(isLanguage(c.code), c.expect, JSON.stringify(c));
});

test('toonLanguages: missing / null / invalid / duplicate / region entries, stored key order kept', () => {
	for (const c of languages.toonLanguages) {
		const e = c.entry;
		const entry = e === null ? null : {
			sourceLanguage: e.sourceLanguage,
			languages: e.languages,
			// the locale maps' keys in their stored order (never sorted)
			title: e.titleLocales?.length ? Object.fromEntries(e.titleLocales.map((l: string) => [l, 'T'])) : undefined,
			i18n: e.i18nLocales?.length ? Object.fromEntries(e.i18nLocales.map((l: string) => [l, 'T'])) : undefined,
		};
		assert.deepEqual(toonLanguages(entry as never), c.expect, JSON.stringify(c));
	}
});

test('localeChain: served, source, the toon\'s languages, no repeats', () => {
	// the TS signature takes a served locale (its callers always have one); the null case is Rust/PHP-only
	for (const c of languages.localeChain.filter((c: { served: string | null }) => c.served !== null)) {
		assert.deepEqual(localeChain(c.served, { source: c.source, languages: c.languages }), c.expect, JSON.stringify(c));
	}
});

test('script kinds, chapter entities and the stored languages list', () => {
	for (const c of script.scriptKinds) assert.equal(isScriptKind(c.kind), c.expect, JSON.stringify(c));
	for (const c of script.chapterEntities) assert.deepEqual(chapterScriptEntities(c.toon, c.chapter, c.season), c.expect, JSON.stringify(c));
	for (const c of script.withToonLanguages) {
		assert.deepEqual(withToonLanguages({}, c.source as Language, c.languages as Language[]).languages, c.expect, JSON.stringify(c));
	}
	// the full entry write: the entry copy carries `sourceLanguage` + the ordered `languages` list
	for (const c of script.withToonLanguagesEntry) {
		assert.deepEqual(withToonLanguages(c.entry ?? {}, c.source as Language, c.languages as Language[]), c.expect, JSON.stringify(c));
	}
});

test('the outline and scene texts keep the actual scene numbers', () => {
	for (const c of script.outlines) assert.deepEqual(scriptOutline(c.text, { chapter: c.chapter }), c.expect, JSON.stringify(c));
});
