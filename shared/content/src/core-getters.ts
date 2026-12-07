// core-getters.ts (#1168 C2, #1169 flag day): the wasm-backed getters behind every shared content export.
// Same names and signatures as the deleted TS bodies in languages.ts / script.ts / neutral.ts / neutralize.ts /
// content.ts and the deleted validate.ts / reach.ts / flow.ts / variables.ts / vn-script.ts / expr twins. Every
// function delegates to the installed module's generated JSON getters: `core()` throws when a caller runs before
// `loadContentCore` finished – never a silent TS fallback.
import type { ToonIndex } from './content.ts';
import type { ToonLanguages } from './languages.ts';
import type { ConversionInput, ConversionStep, ToonConversionInput, ToonConversionStep } from './neutralize.ts';
import { core } from './core.ts';
import type { NeutralLanguages } from './neutral.ts';
import type { Problem, ValidateContext } from './validate-types.ts';
import type { ChapterFlow, FlowOptions, ToonFlowInput, ToonChapterReach, FlowIndex, FlowNode, FlowEdge, DeadThings, ChapterExit, ChapterPictures, ChapterReach, ToonFacts, ToonFactsOptions, FlowFace, FlowImage, VariableRef } from './flow-types.ts';
import type { AnalyseOptions, ExprAnalysis, Expr, ExprProblem, ExprReads, ExprValue, ParsedText, ExprResolver, TextResult, ExprFunction, ExprNamespace, ExprRegistry } from './expr-types.ts';
import type { JumpTargets, StageProblem, Level } from './validate-types.ts';
import type { Repeat } from './recurrence.ts';
import type { VNAction } from './visual-novel.ts';

/** Data-ified targets: null or missing map keys mean unknown. labels are keyed `${toon}/${chapter}`. */
export type CoreValidateContext = Omit<ValidateContext, 'targets' | 'facts'> & {
	facts?: { toon?: string; variables: readonly string[]; labels: readonly string[]; reads?: readonly string[] };
	targets?: { toon: string; toons?: readonly string[]; chapters?: Record<string, readonly number[] | null>; labels?: Record<string, readonly string[] | null> };
};
export interface NeutralValidation {
	problems: Problem[];
}

/** Core-only validation; no TS implementation or fallback. */
export function validateNeutral(kind: string, doc: unknown, languages: NeutralLanguages, ctx: CoreValidateContext | ValidateContext): NeutralValidation {
	return JSON.parse(core().validate_neutral(kind, JSON.stringify(doc ?? null), JSON.stringify(languages), JSON.stringify(coreContext(ctx)))) as NeutralValidation;
}

/** Plain-data options for the wasm boundary. Presentation callbacks are applied by the adapter below. */
export type CoreFlowOptions = Omit<FlowOptions, 'facts' | 'reach' | 'name' | 'text'> & {
	facts?: { toon?: string; variables: readonly string[] | ReadonlySet<string>; reads?: readonly string[] | ReadonlySet<string>; labels: readonly string[] | ReadonlySet<string> };
	reach?: ChapterReach;
};
export function toonFlow(input: ToonFlowInput, options: { season?: number; reach?: Map<number, ToonChapterReach> } = {}): { nodes: FlowNode[]; edges: FlowEdge[]; reach: Map<number, ToonChapterReach> } {
    const encoded = JSON.stringify(input, (key, value) => {
        if (value instanceof Set) return [...value];
        if (key !== 'params' || !value || typeof value !== 'object' || !input.text) return value;
        return { ...value, ...('text' in value ? { text: input.text(value.text) } : {}), ...('label' in value ? { label: input.text(value.label) } : {}) };
    });
    const result = JSON.parse(core().flow_toon(encoded, JSON.stringify({ ...options, ...(options.reach ? { reach: [...options.reach] } : {}) })));
    return { ...result, reach: new Map(result.reach) };
}
export function universeFlow(index: FlowIndex, options: { text?: (value: unknown) => string } = {}): { nodes: FlowNode[]; edges: FlowEdge[] } {
    const input = options.text ? { ...index, toons: index.toons.map(t => ({ ...t, title: options.text!(t.title) })) } : index;
    return JSON.parse(core().flow_universe(JSON.stringify(input)));
}

export function chapterFlow(groups: readonly unknown[], options: CoreFlowOptions | FlowOptions = {}): ChapterFlow {
    return detailFlow(groups, options);
}
export function groupFlow(groups: readonly unknown[], group: number, options: CoreFlowOptions | FlowOptions = {}): ChapterFlow {
    return detailFlow(groups, options, group);
}
export function sliceFlow(groups: readonly unknown[], group: number, slice: number, options: CoreFlowOptions | FlowOptions = {}): ChapterFlow {
    return detailFlow(groups, options, group, slice);
}
function detailFlow(groups: readonly unknown[], options: CoreFlowOptions | FlowOptions, group?: number, slice?: number): ChapterFlow {
	const { facts, ...rest } = options;
	const presentation = options as Pick<FlowOptions, 'name' | 'text'>;
	// Only event params carry the display texts read by the flow getter. IDs and targets stay untouched.
	const encoded = JSON.stringify(groups ?? null, presentation.text ? (key, value) => {
		if (key !== 'params' || !value || typeof value !== 'object') return value;
		return {
			...value,
			...('text' in value ? { text: presentation.text!(value.text) } : {}),
			...('label' in value ? { label: presentation.text!(value.label) } : {})
		};
	} : undefined);
	const encodedOptions = JSON.stringify({
		...rest,
		...(facts ? { facts: { ...facts, variables: [...facts.variables], labels: [...facts.labels], ...(facts.reads ? { reads: [...facts.reads] } : {}) } } : {})
	});
    const mod = core();
    const result = JSON.parse(group === undefined ? mod.flow_chapter(encoded, encodedOptions) : slice === undefined ? mod.flow_group(encoded, group, encodedOptions) : mod.flow_slice(encoded, group, slice, encodedOptions)) as ChapterFlow;
	if (presentation.name) for (const node of result.nodes) {
		if (node.kind === 'group' && node.group !== undefined) node.name = presentation.name(groups[node.group], node.group);
	}
	return result;
}

export function resolveText<T = string>(value: unknown, chain: readonly string[]): T | undefined {
	const wasm = core();
	return value === undefined ? undefined : wasm.neutral_resolve_text(JSON.stringify(value), [...chain]) as T | undefined;
}

/** a locale map's keys in stored order (anything else has no locales – the core's is_language filters the codes) */
const keysOf = (value: unknown): string[] =>
	value !== null && typeof value === 'object' && !Array.isArray(value) ? Object.keys(value) : [];

/** languages.ts `toonLanguages` on the core: the entry's source and its languages, source first */
export function toonLanguages(entry?: Partial<ToonIndex> | null): ToonLanguages {
	const request = JSON.stringify({
		sourceLanguage: entry?.sourceLanguage ?? null,
		languages: entry?.languages ?? [],
		titleLocales: keysOf(entry?.title),
		i18nLocales: keysOf(entry?.i18n)
	});
	return JSON.parse(core().script_toon_languages(request)) as ToonLanguages;
}

/** neutral.ts `toonName` on the core: the entry's title resolved in the locale's chain, the i18n name, else the id */
export function toonName(entry: Partial<Pick<ToonIndex, 'id' | 'title' | 'i18n' | 'sourceLanguage' | 'languages'>> | null | undefined, locale: string): string {
	return JSON.parse(core().neutral_toon_name(entry == null ? undefined : JSON.stringify(entry), locale)) as string;
}

/** content.ts `hasToonTexts` on the core: whether the toon entry holds the toon's texts (its `title` a locale map) */
export function hasToonTexts(entry: unknown): boolean {
	return core().neutralize_has_toon_texts(JSON.stringify(entry));
}

/** neutralize.ts `planConversion` on the core: the neutral versions a chapter / season's per-locale rows become */
export function planConversion(input: ConversionInput): ConversionStep[] {
	return JSON.parse(core().neutralize_plan(JSON.stringify(input))) as ConversionStep[];
}

/** neutralize.ts `planToonConversion` on the core: the toon settings folded into the entry */
export function planToonConversion(input: ToonConversionInput): ToonConversionStep[] {
	return JSON.parse(core().neutralize_plan_toon(JSON.stringify(input))) as ToonConversionStep[];
}

// ── expressions (expr/, #1169): ink's inline `{…}` on the core ────────────────────────────────────────────────
//
// Resolvers can't cross the wasm boundary as closures, so `expr_evaluate_*` take a data map (the expr vectors'
// resolver shape) and report every lookup the map couldn't answer under `requests` (`names` keyed `path.to.name`,
// `calls` keyed `name(argJSON,…)`, `visits` by index). The adapters below run the getter, fill the map from the
// caller's live callbacks and re-run until `requests` comes back empty – call keys depend on evaluated arguments,
// so the loop (not a static pre-pass) is what makes arbitrary resolvers work. Each round only adds keys, so it
// converges; a callback that throws or answers undefined is stored as null = the core's `Missing` (the TS `ask`).

export type { ExprResolver, TextResult, ExprValue, AnalyseOptions, ExprAnalysis, ExprFunction, ExprNamespace, ExprRegistry };

/** the text's `{…}` parsed (spans are UTF-16 offsets, as the TS parseText) */
export function parseText(text: string): ParsedText {
	return JSON.parse(core().expr_parse_text(text)) as ParsedText;
}

/** one expression parsed: `{ expr, problems }` (expr null when it doesn't parse) */
export function parseExpression(source: string): { expr: Expr | null; problems: ExprProblem[] } {
	return JSON.parse(core().expr_parse_expression(source));
}

export function analyseText(text: string, options: AnalyseOptions = {}): ExprAnalysis {
	return JSON.parse(core().expr_analyse_text(text, JSON.stringify({ ...(options.knownNames ? { knownNames: options.knownNames } : {}), ...(options.knownItems ? { knownItems: options.knownItems } : {}) })));
}
export function analyseExpression(source: string, options: AnalyseOptions = {}): ExprAnalysis {
	return JSON.parse(core().expr_analyse_expression(source, JSON.stringify({ ...(options.knownNames ? { knownNames: options.knownNames } : {}), ...(options.knownItems ? { knownItems: options.knownItems } : {}) })));
}

/** a value as the reader sees it (ink's printing) */
export function showValue(value: ExprValue): string {
	return core().expr_show_value(JSON.stringify(value ?? null));
}
/** is a value true the ink way (0, "", false, missing are false) */
export function isTruthy(value: ExprValue): boolean {
	return core().expr_is_truthy(JSON.stringify(value ?? null));
}
/** reach.ts `similarVariable`'s typo hint (expr/analyse editDistance) */
export function exprEditDistance(a: string, b: string): number {
	return core().expr_edit_distance(a, b);
}

let registryCache: { functions: readonly ExprFunction[]; namespaces: readonly ExprNamespace[] } | undefined;
/** `EXPR_FUNCTIONS` / `EXPR_NAMESPACES` from the core registry (one getter, cached) */
export function exprRegistry(): { functions: readonly ExprFunction[]; namespaces: readonly ExprNamespace[] } {
	return (registryCache ??= JSON.parse(core().expr_registry()));
}
export function exprFunctions(): readonly ExprFunction[] {
	return exprRegistry().functions;
}
export function exprNamespaces(): readonly ExprNamespace[] {
	return exprRegistry().namespaces;
}

interface ResolverAnswers {
	names?: Record<string, unknown>;
	calls?: Record<string, unknown>;
	visits?: Record<string, number>;
	seed?: string | number;
	language?: string;
}
interface Requests {
	names: string[];
	calls: string[];
	visits: number[];
}

// Names and list visits are asked up front (analyse's `reads` lists them all – the XR adapter's approach, #1172):
// `&&`/`||` short-circuit, so the core would otherwise reveal only one more name per round and a 16-name `and`
// chain never settled under the old cap of 16 rounds. What the loop still resolves is calls: a call key carries its
// evaluated arguments, so `f(g(x))` asks `g` first and `f` the round after – bounded by EXPR_LIMITS.depth (32).
const ROUNDS = 64;
const ask = <T>(fn: () => T, fallback: T): T => {
	try {
		return fn();
	} catch {
		return fallback;
	}
};

/** fill the answers map with the callbacks' answers to this round's requests; false when nothing new was asked */
function resolveRequests(resolver: ExprResolver, answers: ResolverAnswers, req: Requests): boolean {
	let fresh = false;
	const names = (answers.names ??= {});
	for (const key of req.names) {
		if (Object.hasOwn(names, key)) continue;
		fresh = true;
		names[key] = ask(() => resolver.name(key.split('.')) ?? null, null);
	}
	const calls = (answers.calls ??= {});
	for (const key of req.calls) {
		if (Object.hasOwn(calls, key)) continue;
		fresh = true;
		const paren = key.indexOf('(');
		const name = key.slice(0, paren);
		const args = (JSON.parse(`[${key.slice(paren + 1, -1)}]`) as unknown[]).map((v) => (v === null ? undefined : v));
		calls[key] = ask(() => resolver.call?.(name, args as ExprValue[]) ?? null, null);
	}
	const visits = (answers.visits ??= {});
	for (const index of req.visits) {
		if (Object.hasOwn(visits, index)) continue;
		fresh = true;
		visits[index] = Number(ask(() => resolver.visit?.(index), 0)) || 0;
	}
	return fresh;
}

const answersOf = (resolver: ExprResolver): ResolverAnswers => ({ seed: resolver.seed ?? '', ...(resolver.language ? { language: resolver.language } : {}) });

/** answer every name and list the analyser's `reads` report, before the first evaluate round (#1172) */
function seedRequests(resolver: ExprResolver, answers: ResolverAnswers, reads: ExprReads): void {
	const names = (answers.names ??= {});
	for (const path of reads.names) {
		const key = path.join('.');
		if (!Object.hasOwn(names, key)) names[key] = ask(() => resolver.name(path) ?? null, null);
	}
	const visits = (answers.visits ??= {});
	for (let index = 0; index < reads.sequences; index++) {
		if (!Object.hasOwn(visits, index)) visits[index] = Number(ask(() => resolver.visit?.(index), 0)) || 0;
	}
}

/** a text with its `{…}` evaluated for this reader (the core's evaluateText; see the protocol note above) */
export function evaluateText(text: string, resolver: ExprResolver): TextResult {
	// the contract's fast path (evaluate.ts): a text without `{ } \` comes back as it is – also lets callers run
	// before the wasm install when nothing could be an expression
	const source = String(text ?? '');
	if (!/[{}\\]/.test(source)) return { text: source, problems: [], visited: [] };
	const answers = answersOf(resolver);
	seedRequests(resolver, answers, analyseText(source).reads);
	for (let round = 0; round < ROUNDS; round++) {
		const got = JSON.parse(core().expr_evaluate_text(text, JSON.stringify(answers))) as TextResult & { requests: Requests };
		if (!resolveRequests(resolver, answers, got.requests)) return { text: got.text, problems: got.problems, visited: got.visited };
	}
	throw new Error('evaluateText: resolver requests did not settle');
}

/** one expression's value (event conditions): undefined plus problems when it doesn't parse / evaluate */
export function evaluateExpression(source: string, resolver: ExprResolver): { value: ExprValue; problems: ExprProblem[] } {
	const answers = answersOf(resolver);
	seedRequests(resolver, answers, analyseExpression(source).reads);
	for (let round = 0; round < ROUNDS; round++) {
		const got = JSON.parse(core().expr_evaluate_expression(source, JSON.stringify(answers))) as { value: ExprValue | null; missing: boolean; problems: ExprProblem[]; requests: Requests };
		if (!resolveRequests(resolver, answers, got.requests)) return { value: got.missing ? undefined : (got.value ?? undefined), problems: got.problems };
	}
	throw new Error('evaluateExpression: resolver requests did not settle');
}

// ── flow index / group helpers (flow.ts + reach.ts `toonFacts`, #1169) ───────────────────────────────────────

/** a group's layout: vertical (default), the pinned strip (horizontal) or the endless band (horizontal + `endless`) */
export function groupLayout(g: { renderer?: { type?: unknown; params?: { endless?: unknown } } } | null | undefined): 'vertical' | 'strip' | 'endless' {
	return JSON.parse(core().flow_group_layout(JSON.stringify(g ?? null)));
}
/** the group's `renderer` for a layout – `groupLayout`'s inverse */
export function rendererOf(layout: 'vertical' | 'strip' | 'endless'): { type: string; params?: { endless: boolean } } {
	return JSON.parse(core().flow_renderer_of(JSON.stringify(layout)));
}
/** what OTHER toons do with story variables (the server's flow index): the storage keys they set and read */
export function variablesElsewhere(index: Pick<FlowIndex, 'variables'> | null | undefined, toon: string): { sets: string[]; reads: string[] } {
	return JSON.parse(core().flow_variables_elsewhere(JSON.stringify(index ?? null), toon));
}
/** what other toons' jumps lead into `toon`: its chapters and the labels they name */
export function incomingJumps(index: Pick<FlowIndex, 'edges'> | null | undefined, toon: string): { chapters: number[]; labels: string[] } {
	return JSON.parse(core().flow_incoming_jumps(JSON.stringify(index ?? null), toon));
}
/** the toon's dead things over its chapters (groups with each scene in place of its ref); `facts` = the toon's
 *  (`toonFacts`), its Sets handed over as lists */
export function deadThings(chapters: readonly { number: number; groups: readonly unknown[] }[], facts?: ToonFacts | CoreFacts): DeadThings {
	const plain = facts
		? {
				...(facts.toon ? { toon: facts.toon } : {}),
				variables: [...(facts.variables ?? [])],
				labels: [...(facts.labels ?? [])],
				...(facts.reads ? { reads: [...facts.reads] } : {})
			}
		: null;
	return JSON.parse(core().flow_dead_things(JSON.stringify(chapters), JSON.stringify(plain)));
}
/** plain-data ToonFacts for the wasm boundary: the Sets as lists */
export type CoreFacts = { toon?: string; variables?: readonly string[] | ReadonlySet<string>; reads?: readonly string[] | ReadonlySet<string>; labels?: readonly string[] | ReadonlySet<string> };
const factsOut = (got: { toon?: string; variables: string[]; labels: string[]; reads?: string[] }): ToonFacts => ({
	...(got.toon ? { toon: got.toon } : {}),
	variables: new Set(got.variables),
	labels: new Set(got.labels),
	...(got.reads ? { reads: new Set(got.reads) } : {})
});
/** the facts of a toon from its documents (any JSON), on the core's reach::toon_facts */
export function toonFacts(docs: Iterable<unknown>, options: ToonFactsOptions = {}): ToonFacts {
	const input = {
		...(options.toon ? { toon: options.toon } : {}),
		...(options.incoming ? { incoming: [...options.incoming] } : {}),
		...(options.elsewhere
			? { elsewhere: { ...(options.elsewhere.sets ? { sets: [...options.elsewhere.sets] } : {}), ...(options.elsewhere.reads ? { reads: [...options.elsewhere.reads] } : {}) } }
			: {})
	};
	return factsOut(JSON.parse(core().reach_toon_facts(JSON.stringify([...docs]), JSON.stringify(input))));
}

// ── the flag-day surface (#1169): the rest of the deleted validate.ts / reach.ts / flow.ts / variables.ts /
// vn-script.ts names, same signatures, every algorithm on the core ───────────────────────────────────────────

const factsIn = (facts: ToonFacts | CoreFacts | null | undefined): string =>
	JSON.stringify(
		facts
			? {
					...(facts.toon ? { toon: facts.toon } : {}),
					variables: [...(facts.variables ?? [])],
					labels: [...(facts.labels ?? [])],
					...(facts.reads ? { reads: [...facts.reads] } : {})
				}
			: null
	);

/** a caller-side ValidateContext as the wire form (facts' Sets as lists; callback targets are refused, never skipped) */
export const coreContext = (ctx: ValidateContext | CoreValidateContext | undefined): CoreValidateContext => {
	const c = (ctx ?? {}) as ValidateContext;
	const targets = c.targets as JumpTargets | CoreValidateContext['targets'] | undefined;
	if (targets && (typeof (targets as JumpTargets).chapters === 'function' || typeof (targets as JumpTargets).labels === 'function'))
		throw new Error('validateFile/validateNeutral: targets must be data ({ chapters: { toon: numbers }, labels: { "toon/chapter": labels } }) – callbacks cannot cross the core boundary');
	const { facts: _facts, targets: _targets, ...rest } = c;
	return {
		...rest,
		...(c.facts
			? { facts: { ...(c.facts.toon ? { toon: c.facts.toon } : {}), variables: [...c.facts.variables], labels: [...c.facts.labels], ...(c.facts.reads ? { reads: [...c.facts.reads] } : {}) } }
			: {}),
		...(targets !== undefined ? { targets: targets as CoreValidateContext['targets'] } : {})
	};
};

/** validate.ts `validateFile`: one document in one locale, on the core's validate::document::validate_file */
export function validateFile(kind: string, data: unknown, locale: string, ctx: ValidateContext | CoreValidateContext): Problem[] {
	return JSON.parse(core().validate_file(kind, JSON.stringify(data ?? null), locale, JSON.stringify(coreContext(ctx)))) as Problem[];
}
/** validate.ts `validateLocales`: every locale's document against the source's (files = locale → doc) */
export function validateLocales(kind: string, file: string, files: Record<string, unknown>, primary: string): Problem[] {
	return JSON.parse(core().validate_locales(kind, file, JSON.stringify(files), primary)) as Problem[];
}
/** validate.ts `sceneCastSuggestions`: who the scenes use that the cast lacks (info problems) */
export function sceneCastSuggestions(scene: string[], cast: Record<string, string[]> | null | undefined, file: string): Problem[] {
	return JSON.parse(core().validate_scene_cast(JSON.stringify(scene ?? []), JSON.stringify(cast ?? null), file)) as Problem[];
}
/** validate.ts `stageProblems`: a group's stage problems (`event` / `at` are paths into the group) */
export function stageProblems(g: unknown): StageProblem[] {
	return JSON.parse(core().validate_stage_problems(JSON.stringify(g ?? null))) as StageProblem[];
}
/** validate.ts `exprLevel`: an analyser problem's level in validation */
export function exprLevel(p: { code: string; severity: 'error' | 'warning' } | ExprProblem): Level {
	return core().validate_expr_level(JSON.stringify(p)) as Level;
}
/** validate.ts `textOf`: a dialog / event text as one string (arrays joined) */
export function textOf(value: unknown): string {
	return core().validate_text_of(JSON.stringify(value ?? null));
}

/** reach.ts `chapterReach`: a chapter's reachability */
export function chapterReach(groups: readonly unknown[], facts?: ToonFacts | CoreFacts): ChapterReach {
	return JSON.parse(core().reach_chapter(JSON.stringify(groups ?? []), factsIn(facts))) as ChapterReach;
}
/** reach.ts `factKey`: the storage key of a name as written in the facts' toon */
export function factKey(facts: Pick<ToonFacts, 'toon'> | null | undefined, written: string): string {
	return core().reach_fact_key(facts?.toon, written);
}
/** reach.ts `factNames`: the facts' variables as written in their toon */
export function factNames(facts: Pick<ToonFacts, 'toon' | 'variables'>, keys: Iterable<string> = facts.variables): string[] {
	return JSON.parse(core().reach_fact_names(facts.toon, JSON.stringify([...keys])));
}
/** reach.ts `similarVariable`: another variable whose name looks like `name` (a typo?) */
export function similarVariable(name: string, known: Iterable<string>): string | undefined {
	return (core().reach_similar_variable(name, JSON.stringify([...known])) ?? undefined) as string | undefined;
}
/** reach.ts `askVariable`: the story variable an askText event sets (null for `scope: reader`) */
export function askVariable(e: unknown): string | null {
	return (core().reach_ask_variable(JSON.stringify(e ?? null)) ?? null) as string | null;
}
/** reach.ts `isConditional`: an event that runs only if its test holds */
export function isConditional(e: unknown): boolean {
	return core().reach_is_conditional(JSON.stringify(e ?? null));
}
/** reach.ts `triggerKey`: the key of a slice trigger (same trigger = one run) */
export function triggerKey(trigger: unknown): string {
	return core().reach_trigger_key(JSON.stringify(trigger ?? null));
}
/** reach.ts `runRepeat`: how often a holder's runs run (`trigger.repeat`, `item.repeat`) */
export function runRepeat(holder: unknown): Repeat {
	return JSON.parse(core().reach_run_repeat(JSON.stringify(holder ?? null))) as Repeat;
}
/** reach.ts `neverTrue`: a condition that can never be true (its variable is set nowhere) */
export function neverTrue(condition: unknown, facts: ToonFacts | CoreFacts | undefined): boolean {
	return core().reach_never_true(JSON.stringify(condition ?? null), factsIn(facts));
}

/** variables.ts `variableKey`: the storage key of a written name, seen from `toon` */
export function variableKey(written: string, toon: string): string {
	return core().reach_variable_key(written, toon);
}
/** variables.ts `writtenVariable`: a storage key as it is written in `toon`'s content */
export function writtenVariable(key: string, toon: string): string {
	return core().reach_written_variable(key, toon);
}
/** variables.ts `variableRef`: a written name's domain, toon, plain name and storage key */
export function variableRef(written: string, toon: string): VariableRef {
	return JSON.parse(core().reach_variable_ref(written, toon)) as VariableRef;
}
/** variables.ts `isStoryPath`: a name an expression reads is a story variable (not a namespace member) */
export function isStoryPath(path: readonly string[]): boolean {
	return core().reach_is_story_path(JSON.stringify(path ?? []));
}
/** variables.ts `isWrittenVariable`: a written name is valid where an author types one */
export function isWrittenVariable(written: string): boolean {
	return core().reach_is_written_variable(written);
}

/** flow.ts `conditionText`: a simple test as it reads ("coins >= 3") */
export function conditionText(c: unknown): string {
	return core().flow_condition_text(JSON.stringify(c ?? null));
}
/** flow.ts `scriptFaces`: everyone acting in a script, in order of appearance */
export function scriptFaces(events: readonly unknown[] | null | undefined): FlowFace[] {
	return JSON.parse(core().flow_script_faces(JSON.stringify(events ?? []))) as FlowFace[];
}
/** flow.ts `sliceImage`: a slice's low-variant picture (paths relative to the toon's folder) */
export function sliceImage(slice: unknown, k: number, extra: { toon?: string; group?: number } = {}): FlowImage | undefined {
	return (JSON.parse(core().flow_slice_image(JSON.stringify(slice ?? null), k, JSON.stringify(extra))) ?? undefined) as FlowImage | undefined;
}
/** flow.ts `targetPictures`: where a jump lands – its picture and, into another toon, that toon's avatar as badge */
export function targetPictures(t: unknown, own?: string): Pick<FlowNode, 'image' | 'badge'> {
	return JSON.parse(core().flow_target_pictures(JSON.stringify(t ?? null), own)) as Pick<FlowNode, 'image' | 'badge'>;
}
/** flow.ts `chapterExits`: the ways out of a chapter (one per way, the best status of its edges) */
export function chapterExits(flow: ChapterFlow): ChapterExit[] {
	return JSON.parse(core().flow_chapter_exits(JSON.stringify(flow))) as ChapterExit[];
}
/** flow.ts `chapterPictures`: the chapter's pictures as the flow index lists them */
export function chapterPictures(groups: readonly unknown[], thumbnail?: unknown): ChapterPictures {
	return JSON.parse(core().flow_chapter_pictures(JSON.stringify(groups ?? []), JSON.stringify(thumbnail ?? null))) as ChapterPictures;
}
/** flow.ts `toonReach`: every chapter's reachability and exits over the toon */
export function toonReach(input: ToonFlowInput): Map<number, ToonChapterReach> {
	const encoded = JSON.stringify(input, (_key, value) => (value instanceof Set ? [...value] : value));
	return new Map(JSON.parse(core().flow_toon_reach(encoded)));
}

/** expr/analyse.ts `exprMessage`: a problem's English message */
export function exprMessage(p: Pick<ExprProblem, 'code' | 'args' | 'suggestion'>): string {
	return core().expr_message(JSON.stringify(p));
}
/** expr/analyse.ts `didYouMean`: the closest candidate when it's close enough */
export function didYouMean(word: string, candidates: readonly string[]): string | undefined {
	return (core().expr_did_you_mean(word, JSON.stringify(candidates ?? [])) ?? undefined) as string | undefined;
}
/** expr/analyse.ts `editDistance` (Levenshtein) – kept under its public name */
export { exprEditDistance as editDistance };

// ── vn-script.ts ────────────────────────────────────────────────────────────────────────────────────────────

/** vn-script.ts `isExprCondition`: an `if` with `{ expr }` rather than the simple test */
export function isExprCondition(condition: unknown): boolean {
	return core().vn_is_expr_condition(JSON.stringify(condition ?? null));
}
/**
 * vn-script.ts `testCondition`: does the reader's state pass the test? The simple test is the core's; an expression
 * condition (`{ expr }`) is evaluated here (resolver callbacks can't cross the boundary – evaluateExpression's loop).
 */
export function testCondition(condition: unknown, get: (variable: string) => string | number | undefined, resolver?: ExprResolver): boolean {
	if (isExprCondition(condition)) {
		const expr = (condition as { expr?: string }).expr ?? '';
		if (!expr.trim()) return true;
		const { value } = evaluateExpression(expr, resolver ?? { name: (path) => (isStoryPath(path) ? get(path.join('.')) : undefined) });
		return isTruthy(value);
	}
	const c = (condition ?? null) as { variable?: string } | null;
	return core().vn_test_condition(JSON.stringify(c), JSON.stringify(c?.variable ? (get(c.variable) ?? null) : null));
}
/** vn-script.ts `actionsOf`: a choice's actions as a list */
export function actionsOf(onSelect: unknown): VNAction[] {
	return JSON.parse(core().vn_actions_of(JSON.stringify(onSelect ?? null)));
}
/** vn-script.ts `labelIndex`: the index of the named point `name` in a script (-1 when there is none) */
export function labelIndex(events: readonly unknown[] | null | undefined, name: string): number {
	return core().vn_label_index(JSON.stringify(events ?? []), name);
}
/** vn-script.ts `scriptLabels`: every named point of a script, in order */
export function scriptLabels(events: readonly unknown[] | null | undefined): string[] {
	return JSON.parse(core().vn_script_labels(JSON.stringify(events ?? []))) as string[];
}
/** vn-script.ts `targetToon`: the toon a jump target leads into */
export function targetToon(target: unknown, here: string): string {
	return core().vn_target_toon(JSON.stringify(target ?? null), here);
}
/** vn-script.ts `intoOtherToon`: a chapter target into another toon than `here` */
export function intoOtherToon(target: unknown, here?: string | null): boolean {
	return core().vn_into_other_toon(JSON.stringify(target ?? null), here ?? undefined);
}
/** vn-script.ts `pickJumpLabel`: a random group label from `anyOf`, never `current` (unless it is the only one) */
export function pickJumpLabel(anyOf: readonly string[] | null | undefined, current: string | null | undefined, random: () => number = Math.random): string | null {
	return (core().vn_pick_jump_label(JSON.stringify(anyOf ?? []), current ?? undefined, random()) ?? null) as string | null;
}
/** vn-script.ts `formatClock`: minutes since midnight as a clock */
export function formatClock(minutes: number): string {
	return core().vn_format_clock(minutes);
}
