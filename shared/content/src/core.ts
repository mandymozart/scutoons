// core.ts (#1168 C2): the space-web wasm module the thin content getters delegate to. The app's bootstrap (browser:
// @scutoons/live-deck/content-core; Node / CLI / tests: the same loader with glue path and wasm bytes) awaits the
// singleton init and installs it here BEFORE any eager sync consumer is evaluated – `core()` fails loudly when a
// caller runs ahead of the install. No rule, no fallback here: only the installed module's generated JSON getters.
//
// The export → getter matrix (every TS algorithm in languages.ts / script.ts / neutral.ts / neutralize.ts and
// content.ts's hasToonTexts, and the space-web getter carrying it; JSON in and out unless marked):
//
//   isLanguage            → script_is_language(code)
//   toonLanguages         → script_toon_languages({ sourceLanguage, languages, titleLocales, i18nLocales })
//   withToonLanguages     → script_with_toon_languages_entry({ entry, source, languages }) → entry copy JSON
//   isScriptKind          → script_kind(kind)
//   scriptOutline         → script_outline(text, chapter) → items JSON
//   chapterScriptEntities → script_chapter_entities(toon, chapter, season?) → string[]
//   isLocaleValue         → neutral_is_locale_value(value JSON)
//   localeChain           → script_locale_chain(locale, languages.source, languages.languages) → string[]
//   resolveText           → neutral_resolve_text(value JSON, chain) → value | undefined (null stays null)
//   neutralLocales        → neutral_locales(doc JSON) → string[]
//   servedLocale          → neutral_served(doc JSON, locale, languages JSON) → { locale, fallback }
//   resolveSlice          → neutral_resolve_slice(slice JSON, locale, languages JSON) → Slice JSON
//   previewText           → neutral_preview_text(value JSON, chain) → string JSON
//   resolveGroup          → neutral_resolve_group(doc JSON, locale, languages JSON) → Group JSON
//   resolveChapter/Season/Toon/resolveNeutral → neutral_resolve(kind, doc JSON, locale, languages JSON, status?)
//   toonName              → neutral_toon_name(entry JSON | undefined, locale) → string JSON
//   forEachText           → neutral_for_each_text(kind, doc JSON) → [{ path, value, leaf }] (callback replay)
//   neutralizeDocs/Chapter/Season → neutralize_docs(kind, docs JSON, source) → NeutralizeResult JSON
//   neutralizeToon        → neutralize_toon(entry JSON, docs JSON, source) → NeutralizeResult JSON
//   planConversion        → neutralize_plan(input JSON) → steps JSON
//   planToonConversion    → neutralize_plan_toon(input JSON) → steps JSON
//   hasLegacyToonName     → neutralize_has_legacy_toon_name(entry JSON) → boolean
//   foldToonName          → neutralize_fold_toon_name(entry JSON) → { doc, report }
//   visibleDifferences    → neutralize_visible_differences(report JSON) → rows JSON
//   hasToonTexts          → neutralize_has_toon_texts(entry JSON) → boolean
//   validateNeutral       → validate_neutral(kind, doc JSON, languages JSON, ctx JSON) → { problems }
//   chapterFlow           → flow_chapter(groups JSON, options JSON) → ChapterFlow JSON
//
// Constants and types (LANGUAGES, SCRIPT_KINDS, TOON_TEXT_FIELDS, …) stay TS data – they are generated or declared
// tables, not algorithms. `languages` is handed to the getters as `{ source, languages }` JSON (NeutralLanguages).

/** space-web's content getters – generated wasm-bindgen exports, JSON in and out */
export interface ContentCoreExports {
	validate_neutral(kind: string, doc: string, languages: string, ctx: string): string;
	flow_chapter(groups: string, options: string): string;
	flow_group(groups: string, group: number, options: string): string;
	flow_slice(groups: string, group: number, slice: number, options: string): string;
	flow_toon(input: string, options: string): string;
	flow_universe(index: string): string;
	script_is_language(code: string): boolean;
	script_toon_languages(request: string): string;
	script_with_toon_languages_entry(request: string): string;
	script_locale_chain(served: string | undefined, source: string, languages: string[]): string[];
	script_kind(kind: string): boolean;
	script_outline(text: string, chapter: boolean): string;
	script_chapter_entities(toon: string, chapter: number, season: number | undefined): string[];
	neutral_is_locale_value(value: string): boolean;
	neutral_resolve_text(value: string, chain: string[]): unknown;
	neutral_locales(doc: string): string;
	neutral_served(doc: string, locale: string, languages: string): string;
	neutral_resolve_slice(slice: string, locale: string, languages: string): string;
	neutral_preview_text(value: string, chain: string[]): string;
	neutral_resolve_group(doc: string, locale: string, languages: string): string;
	neutral_resolve(kind: string, doc: string, locale: string, languages: string, status: string | undefined): string;
	neutral_toon_name(entry: string | undefined, locale: string): string;
	neutral_for_each_text(kind: string, doc: string): string;
	neutralize_docs(kind: string, docs: string, source: string): string;
	neutralize_toon(entry: string, docs: string, source: string): string;
	neutralize_plan(input: string): string;
	neutralize_plan_toon(input: string): string;
	neutralize_has_legacy_toon_name(entry: string): boolean;
	neutralize_fold_toon_name(entry: string): string;
	neutralize_visible_differences(report: string): string;
	neutralize_has_toon_texts(entry: string): boolean;
}

let installed: ContentCoreExports | undefined;

/** the bootstrap installs the initialized wasm module; later installs replace it (tests, a fresh cold start) */
export function installCore(mod: ContentCoreExports): void {
	for (const name of Object.keys(CORE_GETTERS) as (keyof ContentCoreExports)[]) {
		if (typeof mod[name] !== 'function') throw new Error(`content core: space-web export ${String(name)} missing`);
	}
	installed = mod;
}

/** test/teardown hook: drop the installed module so the next `core()` fails until a new install */
export function uninstallCore(): void {
	installed = undefined;
}

/** the installed module – throws when a consumer runs before the bootstrap finished (never a silent fallback) */
export function core(): ContentCoreExports {
	if (!installed) throw new Error('content core used before install – await the space-web bootstrap first');
	return installed;
}

/** every getter a content install must carry (the matrix above, checked on install) */
const CORE_GETTERS: Record<keyof ContentCoreExports, true> = {
	validate_neutral: true,
	flow_chapter: true,
	flow_group: true,
	flow_slice: true,
	flow_toon: true,
	flow_universe: true,
	script_is_language: true,
	script_toon_languages: true,
	script_with_toon_languages_entry: true,
	script_locale_chain: true,
	script_kind: true,
	script_outline: true,
	script_chapter_entities: true,
	neutral_is_locale_value: true,
	neutral_resolve_text: true,
	neutral_locales: true,
	neutral_served: true,
	neutral_resolve_slice: true,
	neutral_preview_text: true,
	neutral_resolve_group: true,
	neutral_resolve: true,
	neutral_toon_name: true,
	neutral_for_each_text: true,
	neutralize_docs: true,
	neutralize_toon: true,
	neutralize_plan: true,
	neutralize_plan_toon: true,
	neutralize_has_legacy_toon_name: true,
	neutralize_fold_toon_name: true,
	neutralize_visible_differences: true,
	neutralize_has_toon_texts: true
};
