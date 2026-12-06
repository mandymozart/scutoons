// core-getters.ts (#1168 C2): the wasm-backed getters the shared content exports become once every consumer is
// wired through the space-web bootstrap. Same names and signatures as the TS bodies in languages.ts / script.ts /
// neutral.ts / neutralize.ts / content.ts – per-consumer cuts import from here while index.ts still serves the TS
// implementations for the rest (no flag day). Every function delegates to the installed module's generated JSON
// getters: `core()` throws when a caller runs before `loadContentCore` finished – never a silent TS fallback.
//
// NOT re-exported by index.ts: the names collide with the TS bodies until the flag day swaps them.
import type { ToonIndex } from './content.ts';
import type { ToonLanguages } from './languages.ts';
import type { ConversionInput, ConversionStep, ToonConversionInput, ToonConversionStep } from './neutralize.ts';
import { core } from './core.ts';
import type { NeutralLanguages } from './neutral.ts';
import type { Problem, ValidateContext } from './validate.ts';
import type { ChapterFlow, FlowOptions, ToonFlowInput, ToonChapterReach, FlowIndex, FlowNode, FlowEdge } from './flow.ts';
import type { ChapterReach } from './reach.ts';

/** Data-ified targets: null or missing map keys mean unknown. labels are keyed `${toon}/${chapter}`. */
export type CoreValidateContext = Omit<ValidateContext, 'targets' | 'facts'> & {
	facts?: { toon?: string; variables: readonly string[]; labels: readonly string[]; reads?: readonly string[] };
	targets?: { toon: string; toons?: readonly string[]; chapters?: Record<string, readonly number[] | null>; labels?: Record<string, readonly string[] | null> };
};
export interface NeutralValidation {
	problems: Problem[];
}

/** Core-only path. The TS implementation stays exported for callers not migrated yet; no fallback. */
export function validateNeutral(kind: string, doc: unknown, languages: NeutralLanguages, ctx: CoreValidateContext): NeutralValidation {
	return JSON.parse(core().validate_neutral(kind, JSON.stringify(doc ?? null), JSON.stringify(languages), JSON.stringify(ctx))) as NeutralValidation;
}

/** Plain-data options for the wasm boundary. Presentation callbacks are applied by the adapter below. */
export type CoreFlowOptions = Omit<FlowOptions, 'facts' | 'reach' | 'name' | 'text'> & {
	facts?: { toon?: string; variables: readonly string[]; reads?: readonly string[]; labels: readonly string[] };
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
