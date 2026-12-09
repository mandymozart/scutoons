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
//   parseText/parseExpression → expr_parse_text(text) / expr_parse_expression(source) → ParsedText / {expr, problems} JSON
//   analyseText/analyseExpression → expr_analyse_text(text, options JSON) / expr_analyse_expression(source, options JSON)
//   evaluateText/evaluateExpression → expr_evaluate_text / expr_evaluate_expression (resolver map JSON + `requests` loop,
//                                     see core-getters.ts – closures can't cross the boundary)
//   showValue             → expr_show_value(value JSON) → string · isTruthy → expr_is_truthy(value JSON) → boolean
//   EXPR_FUNCTIONS/EXPR_NAMESPACES → expr_registry() → { functions, namespaces } JSON · editDistance → expr_edit_distance
//   the XR dialect (xr-expressions.ts) → xr_expr_parse / _reads / _evaluate / _evaluate_tree / _message
//   groupLayout/rendererOf → flow_group_layout(group JSON) / flow_renderer_of(layout JSON)
//   variablesElsewhere/incomingJumps → flow_variables_elsewhere / flow_incoming_jumps (index JSON, toon)
//   deadThings             → flow_dead_things(chapters JSON, facts JSON) · toonFacts → reach_toon_facts(docs JSON, options JSON)
//   story level addresses (#1126, deck-story `level` – the Spores tab's `toon:`/`season:`/`chapter:`/… grammar):
//   parseStoryLevel       → story_level_parse(address) → { kind, toon?, season?, chapter?, group?, slice? } | null
//   storyLevelAddress     → story_level_address(level JSON) → address (throws when the fields name no level)
//   stuckPoints           → validate_stuck_points(groups JSON) → StuckPoint[]
//   kanonProblems         → validate_kanon_problems(text, role) → { line, message }[]
//   collageProblems       → validate_collage_problems({ pieces?, host, presets? }) → { level, path, message }[]
//   personaModelSource's fallback → persona_mannequin(body word) → the mannequin's CDN path (#1222: the blocking
//                                   figure's one table, cast::Body – no TS twin)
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
	expr_parse_text(text: string): string;
	expr_parse_expression(source: string): string;
	expr_analyse_text(text: string, options: string): string;
	expr_analyse_expression(source: string, options: string): string;
	expr_evaluate_text(text: string, resolver: string): string;
	expr_evaluate_expression(source: string, resolver: string): string;
	expr_show_value(value: string): string;
	expr_is_truthy(value: string): boolean;
	expr_registry(): string;
	expr_edit_distance(a: string, b: string): number;
	xr_expr_parse(source: string): string;
	xr_expr_reads(source: string): string;
	xr_expr_evaluate(source: string, variables: string): string;
	xr_expr_evaluate_tree(tree: string, variables: string): string;
	xr_expr_message(problem: string): string;
	flow_group_layout(group: string): string;
	flow_renderer_of(layout: string): string;
	flow_variables_elsewhere(index: string, toon: string): string;
	flow_incoming_jumps(index: string, toon: string): string;
	flow_dead_things(chapters: string, facts: string): string;
	reach_toon_facts(docs: string, options: string): string;
	validate_stuck_points(groups: string): string;
	validate_kanon_problems(text: string, role: string): string;
	validate_collage_problems(request: string): string;
	story_level_parse(address: string): string | undefined;
	story_level_address(level: string): string;
	/** #1222: the mannequin of a body preset word (cast::Body::mannequin, none/unknown = two-legs) – the blocking figure's CDN path */
	persona_mannequin(body: string): string;
	// #1169 flag day: the rest of the deleted validate / reach / flow / variables / vn-script surface
	validate_file(kind: string, data: string, locale: string, ctx: string): string;
	validate_locales(kind: string, file: string, files: string, primary: string): string;
	validate_scene_cast(scene: string, cast: string, file: string): string;
	validate_stage_problems(g: string): string;
	validate_expr_level(problem: string): string;
	validate_text_of(value: string): string;
	reach_chapter(groups: string, facts: string): string;
	reach_fact_key(toon: string | undefined, written: string): string;
	reach_fact_names(toon: string | undefined, keys: string): string;
	reach_similar_variable(name: string, known: string): unknown;
	reach_ask_variable(e: string): unknown;
	reach_is_conditional(e: string): boolean;
	reach_trigger_key(trigger: string): string;
	reach_run_repeat(holder: string): string;
	reach_never_true(condition: string, facts: string): boolean;
	reach_variable_key(written: string, toon: string): string;
	reach_written_variable(key: string, toon: string): string;
	reach_variable_ref(written: string, toon: string): string;
	reach_is_story_path(path: string): boolean;
	reach_is_written_variable(written: string): boolean;
	flow_condition_text(c: string): string;
	flow_script_faces(events: string): string;
	flow_slice_image(slice: string, k: number, extra: string): string;
	flow_target_pictures(target: string, own: string | undefined): string;
	flow_chapter_exits(flow: string): string;
	flow_chapter_pictures(groups: string, thumbnail: string): string;
	flow_toon_reach(input: string): string;
	expr_message(problem: string): string;
	expr_did_you_mean(word: string, candidates: string): unknown;
	vn_is_expr_condition(condition: string): boolean;
	vn_test_condition(condition: string, value: string): boolean;
	vn_actions_of(on_select: string): string;
	vn_label_index(events: string, name: string): number;
	vn_script_labels(events: string): string;
	vn_target_toon(target: string, here: string): string;
	vn_into_other_toon(target: string, here: string | undefined): boolean;
	vn_pick_jump_label(any_of: string, current: string | undefined, rand: number): unknown;
	vn_format_clock(minutes: number): string;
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
	neutralize_has_toon_texts: true,
	expr_parse_text: true,
	expr_parse_expression: true,
	expr_analyse_text: true,
	expr_analyse_expression: true,
	expr_evaluate_text: true,
	expr_evaluate_expression: true,
	expr_show_value: true,
	expr_is_truthy: true,
	expr_registry: true,
	expr_edit_distance: true,
	xr_expr_parse: true,
	xr_expr_reads: true,
	xr_expr_evaluate: true,
	xr_expr_evaluate_tree: true,
	xr_expr_message: true,
	flow_group_layout: true,
	flow_renderer_of: true,
	flow_variables_elsewhere: true,
	flow_incoming_jumps: true,
	flow_dead_things: true,
	reach_toon_facts: true,
	validate_stuck_points: true,
	validate_kanon_problems: true,
	validate_collage_problems: true,
	story_level_parse: true,
	story_level_address: true,
	persona_mannequin: true,
	validate_file: true,
	validate_locales: true,
	validate_scene_cast: true,
	validate_stage_problems: true,
	validate_expr_level: true,
	validate_text_of: true,
	reach_chapter: true,
	reach_fact_key: true,
	reach_fact_names: true,
	reach_similar_variable: true,
	reach_ask_variable: true,
	reach_is_conditional: true,
	reach_trigger_key: true,
	reach_run_repeat: true,
	reach_never_true: true,
	reach_variable_key: true,
	reach_written_variable: true,
	reach_variable_ref: true,
	reach_is_story_path: true,
	reach_is_written_variable: true,
	flow_condition_text: true,
	flow_script_faces: true,
	flow_slice_image: true,
	flow_target_pictures: true,
	flow_chapter_exits: true,
	flow_chapter_pictures: true,
	flow_toon_reach: true,
	expr_message: true,
	expr_did_you_mean: true,
	vn_is_expr_condition: true,
	vn_test_condition: true,
	vn_actions_of: true,
	vn_label_index: true,
	vn_script_labels: true,
	vn_target_toon: true,
	vn_into_other_toon: true,
	vn_pick_jump_label: true,
	vn_format_clock: true
};
