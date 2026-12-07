// The XR dialect of the expression language on the core (deck-story `expr::xr`): what an experience's rules and texts
// read – plain variables, no functions, no dotted names, no lists; a text is Markdown source. The names and contracts
// are those of the copied XR engine's `text/expressions.ts`, so an importer changes only its import.
import { core } from './core.ts';
import { isTruthy, showValue } from './core-getters.ts';
import type { Expr, ExprProblem, ExprValue } from './expr-types.ts';

export { isTruthy, showValue };
export type { Expr, ExprProblem, ExprValue };

/** a variable's value by its name, undefined when it is not set; a plain read: asked once per evaluation, in any order */
export type VariableLookup = (name: string) => unknown;

export interface ParsedExpression {
	/** null when it does not parse */
	expr: Expr | null;
	/** it does not parse, or uses what a rule cannot (a function, a dotted name) */
	problems: ExprProblem[];
}

export interface ExpressionResult {
	value: ExprValue;
	/** false when it does not parse or cannot be evaluated; a variable that is not set is only a warning */
	ok: boolean;
	problems: ExprProblem[];
}

export interface TextResult {
	/** Markdown source, printed values escaped */
	text: string;
	problems: ExprProblem[];
}

/** run `getter`, answer the variables it asks for, run it again */
function answered<T extends { requests: string[] }>(getter: (variables: string) => string, lookup: VariableLookup): Omit<T, 'requests'> {
	const first = JSON.parse(getter('{}')) as T;
	if (!first.requests.length) return first;
	const variables: Record<string, unknown> = Object.create(null);
	for (const name of first.requests) {
		let value: unknown;
		try {
			value = lookup(name);
		} catch {
			value = undefined;
		}
		variables[name] = ['string', 'number', 'boolean'].includes(typeof value) ? value : null;
	}
	return JSON.parse(getter(JSON.stringify(variables))) as T;
}

/** one expression (a rule's `when`); the whole source must be one expression */
export function parseExpression(source: string): ParsedExpression {
	return JSON.parse(core().xr_expr_parse(String(source ?? ''))) as ParsedExpression;
}

/** an expression's value: of a source, or of a tree `parseExpression` gave (parse once, evaluate at every event) */
export function evaluateExpression(source: string | Expr, lookup: VariableLookup): ExpressionResult {
	const tree = typeof source === 'string' ? null : JSON.stringify(source);
	const { ok, value, problems } = answered<{ ok: boolean; value: ExprValue | null; problems: ExprProblem[]; requests: string[] }>(
		(variables) => (tree === null ? core().xr_expr_evaluate(source as string, variables) : core().xr_expr_evaluate_tree(tree, variables)),
		lookup
	);
	return { ok, value: value ?? undefined, problems };
}

/** a text with its `{…}` evaluated against the variables */
export function evaluateText(text: string, lookup: VariableLookup): TextResult {
	const { text: shown, problems } = answered<TextResult & { requests: string[] }>((variables) => core().xr_expr_evaluate_text(String(text ?? ''), variables), lookup);
	return { text: shown, problems };
}

/** the variables an expression reads, each once in its order ([] when it does not parse) */
export function expressionVariables(source: string): string[] {
	return JSON.parse(core().xr_expr_reads(String(source ?? ''))) as string[];
}

/** a problem in words, for an XR author */
export function exprMessage(problem: Pick<ExprProblem, 'code' | 'args'>): string {
	return core().xr_expr_message(JSON.stringify(problem));
}
