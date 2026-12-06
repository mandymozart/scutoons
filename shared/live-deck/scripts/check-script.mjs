// Run after the production space-web build (`npm run build:wasm -w shared/live-deck`). These calls execute the
// exported Rust ops of deck-story `script` in WebAssembly against the shared cases every language runs
// (server/schema/tables/{languages,script}.vectors.json) – not a parallel copy.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import {
    initSync,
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
} from '../wasm/space_web.js';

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
