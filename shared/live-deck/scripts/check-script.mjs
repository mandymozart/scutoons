// Run after the production space-web build (`npm run build:wasm -w shared/live-deck`). These calls execute the
// exported Rust ops of deck-story `script` in WebAssembly against the shared cases every language runs
// (server/schema/tables/{languages,script}.vectors.json) – not a parallel copy.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
    initSync,
    neutral_for_each_text,
    neutral_is_locale_value,
    neutral_locales,
    neutral_preview_text,
    neutral_resolve,
    neutral_resolve_group,
    neutral_resolve_slice,
    neutral_resolve_text,
    neutral_served,
    neutral_toon_name,
    neutralize_docs,
    neutralize_fold_toon_name,
    neutralize_has_legacy_toon_name,
    neutralize_has_toon_texts,
    neutralize_plan,
    neutralize_plan_toon,
    neutralize_toon,
    neutralize_visible_differences,
    script_chapter_entities,
    script_is_language,
    script_kind,
    script_keys,
    script_languages,
    script_locale_chain,
    script_outline,
    script_scene_text,
    script_season_reference,
    script_toon_languages,
    script_with_toon_languages,
    script_with_toon_languages_entry,
} from '../wasm/space_web.js';
import { readdirSync } from 'node:fs';

initSync({ module: readFileSync(new URL('../wasm/space_web_bg.wasm', import.meta.url)) });

const table = (name) => JSON.parse(readFileSync(new URL(`../../../server/schema/tables/${name}`, import.meta.url), 'utf8'));
const languages = table('languages.vectors.json');
const script = table('script.vectors.json');

const listed = JSON.parse(script_languages());
assert.deepEqual(listed, { languages: languages.languages, default: languages.default });
for (const c of languages.isLanguage) assert.equal(script_is_language(c.code), c.expect, JSON.stringify(c));
for (const c of languages.toonLanguages) {
    const entry = c.entry ?? {};
    const request = JSON.stringify({
        sourceLanguage: entry.sourceLanguage ?? null,
        languages: entry.languages ?? [],
        titleLocales: entry.titleLocales ?? [],
        i18nLocales: entry.i18nLocales ?? [],
    });
    assert.deepEqual(JSON.parse(script_toon_languages(request)), c.expect, JSON.stringify(c));
}
for (const c of languages.localeChain) assert.deepEqual(script_locale_chain(c.served ?? undefined, c.source, c.languages), c.expect, JSON.stringify(c));
console.log('WASM script languages, toonLanguages and localeChain passed the shared cases.');

for (const c of script.scriptKinds) assert.equal(script_kind(c.kind), c.expect, JSON.stringify(c));
for (const c of script.chapterEntities) assert.deepEqual(script_chapter_entities(c.toon, c.chapter, c.season ?? undefined), c.expect, JSON.stringify(c));
for (const c of script.withToonLanguages) assert.deepEqual(script_with_toon_languages(c.source, c.languages), c.expect, JSON.stringify(c));
for (const c of script.seasonReference) assert.deepEqual(JSON.parse(script_season_reference(c.reference) ?? 'null'), c.expect, JSON.stringify(c));
for (const c of script.scriptKeys) assert.deepEqual(script_keys(c.reference, c.locales), c.expect, JSON.stringify(c));
for (const c of script.outlines) assert.deepEqual(JSON.parse(script_outline(c.text, c.chapter)), c.expect, JSON.stringify(c));
for (const c of script.sceneTexts) assert.equal(script_scene_text(c.text, c.chapter, c.number) ?? null, c.expect, JSON.stringify(c));
console.log('WASM script kinds, chapter entities, the stored languages list, references, keys, outlines and scene texts passed.');

// #1167: the full index-entry write (the entry copy carries sourceLanguage + the ordered languages list)
for (const c of script.withToonLanguagesEntry) {
    const got = JSON.parse(script_with_toon_languages_entry(JSON.stringify({ entry: c.entry ?? null, source: c.source, languages: c.languages })));
    assert.deepEqual(got, c.expect, JSON.stringify(c));
    // the stored key order is kept, never sorted
    assert.equal(script_with_toon_languages_entry(JSON.stringify({ entry: c.entry ?? null, source: c.source, languages: c.languages })), JSON.stringify(c.expect), JSON.stringify(c));
}
console.log('WASM withToonLanguages entry write passed the shared cases.');

const neutral = table('neutral.vectors.json');
const neutralize = table('neutralize.vectors.json');

for (const c of neutral.isLocaleValue) assert.equal(neutral_is_locale_value(JSON.stringify(c.value)), c.expect, JSON.stringify(c));
for (const c of neutral.resolveText) {
    const got = neutral_resolve_text(JSON.stringify(c.value), c.chain);
    // absent resolves to undefined, never JSON null – the transport keeps the TS contract's distinction
    if (c.expect === null) assert.equal(got, undefined, JSON.stringify(c));
    else assert.deepEqual(got, c.expect, JSON.stringify(c));
}
for (const c of neutral.previewText) assert.equal(JSON.parse(neutral_preview_text(JSON.stringify(c.value), c.chain)), c.expect, JSON.stringify(c));
for (const c of neutral.neutralLocales) assert.deepEqual(JSON.parse(neutral_locales(JSON.stringify(c.doc))), c.expect, JSON.stringify(c));
for (const c of neutral.servedLocale) assert.deepEqual(JSON.parse(neutral_served(JSON.stringify(c.doc), c.locale, JSON.stringify(c.languages))), c.expect, JSON.stringify(c));
for (const c of neutral.resolveSlice) assert.deepEqual(JSON.parse(neutral_resolve_slice(JSON.stringify(c.doc), c.locale, JSON.stringify(c.languages))), c.expect, JSON.stringify(c));
for (const c of neutral.resolveGroup) assert.deepEqual(JSON.parse(neutral_resolve_group(JSON.stringify(c.doc), c.locale, JSON.stringify(c.languages))), c.expect, JSON.stringify(c));
for (const c of neutral.toonName) assert.equal(JSON.parse(neutral_toon_name(c.entry === null ? undefined : JSON.stringify(c.entry), c.locale)), c.expect, JSON.stringify(c));
console.log('WASM neutral vectors passed.');

// the golden fixtures shared/content/test/fixtures/neutral/*.json – the same files TS and PHP read
const fixturesDir = new URL('../../content/test/fixtures/neutral/', import.meta.url);
for (const file of readdirSync(fixturesDir).filter((f) => f.endsWith('.json'))) {
    const f = JSON.parse(readFileSync(new URL(file, fixturesDir), 'utf8'));
    for (const c of f.cases) {
        const got = JSON.parse(neutral_resolve(f.kind, JSON.stringify(f.doc), c.locale, JSON.stringify(f.languages), f.status ?? undefined));
        assert.deepEqual(got, c.expected, `${file} ${c.locale}`);
    }
}
console.log('WASM resolveNeutral passed the golden fixtures.');

for (const c of neutralize.forEachText) assert.deepEqual(JSON.parse(neutral_for_each_text(c.kind, JSON.stringify(c.doc))), c.expect, JSON.stringify(c));
for (const c of neutralize.neutralizeDocs) {
    if (c.expect === 'throws') assert.throws(() => neutralize_docs(c.kind, JSON.stringify(c.docs), c.source), JSON.stringify(c));
    else assert.deepEqual(JSON.parse(neutralize_docs(c.kind, JSON.stringify(c.docs), c.source)), c.expect, JSON.stringify(c));
}
for (const c of neutralize.neutralizeToon) {
    if (c.expect === 'throws') assert.throws(() => neutralize_toon(JSON.stringify(c.entry), JSON.stringify(c.docs), c.source), JSON.stringify(c));
    else assert.deepEqual(JSON.parse(neutralize_toon(JSON.stringify(c.entry), JSON.stringify(c.docs), c.source)), c.expect, JSON.stringify(c));
}
for (const c of neutralize.planConversion) assert.deepEqual(JSON.parse(neutralize_plan(JSON.stringify(c.input))), c.expect, JSON.stringify(c));
for (const c of neutralize.planToonConversion) assert.deepEqual(JSON.parse(neutralize_plan_toon(JSON.stringify(c.input))), c.expect, JSON.stringify(c));
for (const c of neutralize.foldToonName) assert.deepEqual(JSON.parse(neutralize_fold_toon_name(JSON.stringify(c.entry))), c.expect, JSON.stringify(c));
for (const c of neutralize.hasLegacyToonName) assert.equal(neutralize_has_legacy_toon_name(JSON.stringify(c.entry)), c.expect, JSON.stringify(c));
for (const c of neutralize.hasToonTexts) assert.equal(neutralize_has_toon_texts(JSON.stringify(c.entry)), c.expect, JSON.stringify(c));
for (const c of neutralize.visibleDifferences) assert.deepEqual(JSON.parse(neutralize_visible_differences(JSON.stringify(c.report))), c.expect, JSON.stringify(c));
console.log('WASM neutralize vectors passed.');
