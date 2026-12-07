// expr-types.ts (#1169 flag day): the expression engine's types – the parser, analyser, evaluator and registry are
// the core's (deck-story `expr`, reached through core-getters.ts). These mirror the wire JSON the `expr_*` getters
// return; the AST shapes are the same on both sides (spans are UTF-16 offsets, end exclusive).

export type ExprValue = string | number | boolean | undefined;

export interface Span {
	start: number;
	end: number;
}

export type BinaryOp = '||' | '&&' | '==' | '!=' | '<' | '<=' | '>' | '>=' | '+' | '-' | '*' | '/' | '%';

export type Expr =
	| (Span & { type: 'num'; value: number })
	| (Span & { type: 'str'; value: string })
	| (Span & { type: 'bool'; value: boolean })
	/** a name: `coins` (story variable) or `map.total` (a namespace's member) – never a property read on a value */
	| (Span & { type: 'name'; path: string[] })
	/** a registered function: `clock(t)`, `inventory.has("x")` (dotted name joined with `.`) */
	| (Span & { type: 'call'; name: string; args: Expr[] })
	| (Span & { type: 'unary'; op: '-' | '!'; arg: Expr })
	| (Span & { type: 'binary'; op: BinaryOp; left: Expr; right: Expr });

/** ink's sequence kinds: `{a|b}` / `{$a|b}` sequence (stops on the last), `{&…}` cycle, `{~…}` shuffle, `{!…}` once-only,
 *  `{~!…}` shuffle once, `{~$…}` shuffle stopping */
export type ListKind = 'sequence' | 'cycle' | 'shuffle' | 'once' | 'shuffle-once' | 'shuffle-stopping';

/** a run of text nodes (a branch of a conditional, an element of a list) */
export interface Content extends Span {
	nodes: TextNode[];
}

export type TextNode =
	| (Span & { type: 'text'; value: string })
	/** `{x}` */
	| (Span & { type: 'print'; expr: Expr })
	/** `{cond: then|else}` */
	| (Span & { type: 'cond'; cond: Expr; then: Content; else: Content | null })
	/** `{a|b}`, `{&a|b}` … – `index` = the list's number in the text (document order, from 0): its visit-count key */
	| (Span & { type: 'list'; kind: ListKind; index: number; items: Content[] })
	/** a construct that didn't parse: renders nothing (its problem is in `problems`) */
	| (Span & { type: 'bad' });

/** a problem with a stable `code` (messages: exprMessage); `args` fill the message, `suggestion` = "did you mean" */
export interface ExprProblem extends Span {
	code: string;
	severity: 'error' | 'warning';
	args?: string[];
	suggestion?: string;
}

export interface ParsedText {
	nodes: TextNode[];
	problems: ExprProblem[];
	/** how many `{…}` constructs (nested ones included) */
	constructs: number;
	/** how many lists (sequences / cycles / shuffles / once-only) – their `index` runs 0 … lists-1 */
	lists: number;
}

/** safety limits (EXPRESSIONS.md §1): per expression 500 characters, depth 32, 64 nodes; per text 50 constructs –
 *  the core enforces the same; declared for UI copy */
export const EXPR_LIMITS = {
	length: 500,
	depth: 32,
	nodes: 64,
	constructs: 50,
	/** a text with `{…}` longer than this isn't evaluated */
	text: 10000,
	/** strings (values, results) are cut here */
	string: 2000,
} as const;

/** what the reader answers – a SCUTOONS resolver against the fixed namespaces (EXPR_NAMESPACES), never generic access */
export interface ExprResolver {
	/** a name's value: `['coins']`, `['map', 'total']` – undefined when there is none */
	name(path: readonly string[]): unknown;
	/** a state function (`has`, `count`, `inventory.has` …): undefined when there is no answer */
	call?(name: string, args: readonly ExprValue[]): unknown;
	/** how many times the text's list `index` was shown BEFORE this showing (0 the first time) */
	visit?(index: number): number;
	/** shuffles and random(): fixed per seed (reader + text) */
	seed?: string | number;
	/** the text's language (BCP 47) for number() / upper() … */
	language?: string;
}

export interface TextResult {
	text: string;
	problems: ExprProblem[];
	/** the lists shown this time (their `index`): the reader adds one visit to each */
	visited: number[];
}

// ── registry ─────────────────────────────────────────────────────────────────────────────────────────────────

export type ExprType = 'number' | 'string' | 'boolean' | 'any';

export interface ExprParam {
	name: string;
	type: ExprType;
}

export interface ExprText {
	de: string;
	en: string;
}

export interface ExprFunction {
	name: string;
	params: ExprParam[];
	/** the last parameter repeats (`min(a, b, c)`) */
	variadic?: boolean;
	result: ExprType;
	/** reads the reader's state: answered by the resolver's `call`, not by the core's pure implementations */
	state?: boolean;
	description: ExprText;
	example: string;
}

export interface ExprMember {
	/** the member's name inside its namespace (`total` of `map.total`) */
	name: string;
	/** a value (`map.total`) or a function (`inventory.has("x")`) */
	kind: 'value' | 'function';
	type: ExprType;
	params?: ExprParam[];
	description: ExprText;
}

export interface ExprNamespace {
	name: string;
	description: ExprText;
	members: ExprMember[];
}

// ── analyser ─────────────────────────────────────────────────────────────────────────────────────────────────

export interface ExprRegistry {
	functions: readonly ExprFunction[];
	namespaces: readonly ExprNamespace[];
}

export interface ExprDiagnostic extends ExprProblem {
	message: string;
}

export interface ExprReads {
	/** names read, each once, in order: `['coins']`, `['map', 'total']` */
	names: string[][];
	/** functions called, each name + literal arguments once: an argument that isn't a literal is null */
	functions: { name: string; literalArgs: (string | number | boolean | null)[] }[];
	/** how many lists (sequences / cycles / shuffles / once-only) */
	sequences: number;
}

export interface ExprAnalysis {
	errors: ExprDiagnostic[];
	reads: ExprReads;
	constructs: number;
}

export interface AnalyseOptions {
	registry?: ExprRegistry;
	/** the story variables there are, as written in this toon (`coins`, `global.coins`, `toptoy.coins` – variables.ts):
	 *  an unknown one becomes a warning with a suggestion */
	knownNames?: readonly string[];
	/** the item catalog's ids: `inventory.<item>` (how many the reader has) is checked against them – an unknown one warns
	 *  with a suggestion; none = any `inventory.<x>` is taken as an item (agents/BACKLOG.md 10.38) */
	knownItems?: readonly string[];
}
