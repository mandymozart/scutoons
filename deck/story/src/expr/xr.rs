//! The XR dialect's own surface (`XR`, mod.rs): an experience's rules and texts read plain variables – no functions,
//! no dotted names, no lists. Parsing and evaluating are the story's; here are a rule's extra checks, what an
//! expression reads, the messages an XR author sees and the JSON the wasm getters carry. What a rule does with a
//! value (events, actions, typed variables) is the XR engine's (shared/xr-engine), and texts are not evaluated there
//! yet: `evaluate_text_json` is the dialect's contract for them, held by the vectors.
//!
//! A rule is parsed once and its tree evaluated at every event: `evaluate_tree_json` takes the tree `parse_json` gave.

use super::analyse::fill;
use super::evaluate::{evaluate_parsed, evaluate_text_in, ExprResolver};
use super::json::{expr_of_json, expr_to_json, problem_to_json, value_to_json, JsonResolver};
use super::parse::{parse_expression, parse_text_in};
use super::{Content, Expr, ExprKind, ExprProblem, NodeKind, TextNode, Value, XR};
use crate::json::Json;

/// blank the way JS `trim` sees it
fn is_blank(text: &str) -> bool {
    text.chars().all(|c| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}

/// One expression (a rule's `when`, a set action's value): the tree, and as errors what a rule can't use
pub fn parse(source: &str) -> (Option<Expr>, Vec<ExprProblem>) {
    if is_blank(source) {
        return (None, vec![ExprProblem::error("empty-expression", 0, super::utf16_len(source), None)]);
    }
    let (expr, mut problems) = parse_expression(source);
    if let Some(expr) = &expr {
        refused(expr, &mut problems);
    }
    (expr, problems)
}

fn refused(e: &Expr, problems: &mut Vec<ExprProblem>) {
    let mut error = |code: &str, arg: String| problems.push(ExprProblem::error(code, e.span.start, e.span.end, Some(vec![arg])));
    match &e.kind {
        ExprKind::Call { name, .. } => error("unknown-function", name.clone()),
        ExprKind::Name(path) if path.len() > 1 => error("dotted-name", path.join(".")),
        _ => {}
    }
    children(e, &mut |child| refused(child, problems));
}

fn children<'a>(e: &'a Expr, each: &mut dyn FnMut(&'a Expr)) {
    match &e.kind {
        ExprKind::Call { args, .. } => args.iter().for_each(each),
        ExprKind::Unary { arg, .. } => each(arg),
        ExprKind::Binary { left, right, .. } => {
            each(left);
            each(right);
        }
        _ => {}
    }
}

/// the names an expression reads, each once in its order
fn reads(e: &Expr, names: &mut Vec<String>) {
    if let ExprKind::Name(path) = &e.kind {
        let name = path.join(".");
        if !names.contains(&name) {
            names.push(name);
        }
    }
    children(e, &mut |child| reads(child, names));
}

fn node_reads(nodes: &[TextNode], names: &mut Vec<String>) {
    let inside = |c: &Content, names: &mut Vec<String>| node_reads(&c.nodes, names);
    for node in nodes {
        match &node.kind {
            NodeKind::Print(e) => reads(e, names),
            NodeKind::Cond { cond, then, otherwise } => {
                reads(cond, names);
                inside(then, names);
                otherwise.iter().for_each(|c| inside(c, names));
            }
            _ => {}
        }
    }
}

/// the variables an expression reads, each once in its order (none when it doesn't parse)
pub fn expression_reads(source: &str) -> Vec<String> {
    let mut names = vec![];
    if let (Some(expr), _) = parse(source) {
        reads(&expr, &mut names);
    }
    names
}

/// the variables a text reads, each once in the text's order
pub fn text_reads(text: &str) -> Vec<String> {
    let mut names = vec![];
    node_reads(&parse_text_in(text, &XR).nodes, &mut names);
    names
}

/// `(ok, value, problems)` – not ok when the source doesn't parse, uses what a rule can't, or can't be evaluated
pub fn evaluate(source: &str, resolver: &impl ExprResolver) -> (bool, Value, Vec<ExprProblem>) {
    match parse(source) {
        (Some(expr), problems) if problems.is_empty() => evaluate_parsed(&expr, resolver, &XR),
        (_, problems) => (false, Value::Missing, problems),
    }
}

/// A problem in words, as an XR author reads it
pub fn message(code: &str, args: &[String]) -> String {
    let template = match code {
        "unterminated-string" => "a text in quotes is not closed",
        "single-equals" => "= is no comparison – write ==",
        "unsupported-operator" => "{0} is no operator here",
        "unexpected-char" => "{0} is not allowed in braces",
        "unexpected" => "{0} does not belong here",
        "too-long" | "too-many-nodes" => "the expression is too long",
        "too-deep" => "nested too deeply",
        "missing-paren" => "a ( is not closed",
        "expected-value" => "a value is missing",
        "stray-close" => "a } without its { – write \\} for the character",
        "missing-close" => "a { is not closed – write \\{ for the character",
        "empty-braces" => "empty braces",
        "too-many-constructs" => "more than {0} variables in one text",
        "text-too-long" => "the text is longer than {0} characters: its variables are not filled in",
        "conditional-too-many" => "a condition has one else part: {condition: then|else}",
        "unsupported-list" => "lists ({a|b}) are no part of an experience's text",
        "unknown-function" => "{0}() – an experience's texts and rules have no functions",
        "dotted-name" => "{0} – a variable's name has no dot",
        "empty-expression" => "the condition is empty",
        "missing-value" => "{0} is not set – it shows as nothing",
        "not-a-number" => "{0} needs numbers",
        "compare-text" => "{0} compares numbers, not texts",
        "division-by-zero" => "division by zero",
        _ => code,
    };
    fill(template, args)
}

// ── JSON for the wasm getters ────────────────────────────────────────────────────────────────────────────────
//
// `variables` is a plain map (name → value). `requests` lists every variable the expression or text reads that the
// map lacks – the names are fixed by the source, so a caller fills the map once and calls a second time.

fn names_json(names: &[String]) -> Json {
    Json::Array(names.iter().map(|n| Json::String(n.clone())).collect())
}

fn problems_json(problems: &[ExprProblem]) -> Json {
    Json::Array(problems.iter().map(problem_to_json).collect())
}

fn requests(names: &[String], variables: &Json) -> (String, Json) {
    let absent: Vec<String> = names.iter().filter(|n| !n.contains('.') && !variables.has(n)).cloned().collect();
    ("requests".to_string(), names_json(&absent))
}

fn resolver(variables: &Json) -> Json {
    Json::Object(vec![("names".to_string(), variables.clone())])
}

fn result((ok, value, problems): (bool, Value, Vec<ExprProblem>), requests: (String, Json)) -> Json {
    Json::Object(vec![
        ("ok".to_string(), Json::Bool(ok)),
        ("value".to_string(), value_to_json(&value)),
        ("problems".to_string(), problems_json(&problems)),
        requests,
    ])
}

/// `{ expr | null, problems }`
pub fn parse_json(source: &str) -> Json {
    let (expr, problems) = parse(source);
    Json::Object(vec![
        ("expr".to_string(), expr.as_ref().map(expr_to_json).unwrap_or(Json::Null)),
        ("problems".to_string(), problems_json(&problems)),
    ])
}

pub fn reads_json(source: &str) -> Json {
    names_json(&expression_reads(source))
}

/// `{ ok, value | null, problems, requests }`
pub fn evaluate_json(source: &str, variables: &Json) -> Json {
    result(evaluate(source, &JsonResolver::new(&resolver(variables))), requests(&expression_reads(source), variables))
}

/// the same for a tree `parse_json` gave; its parse problems are not asked again
pub fn evaluate_tree_json(tree: &Json, variables: &Json) -> Result<Json, String> {
    let expr = expr_of_json(tree)?;
    let mut names = vec![];
    reads(&expr, &mut names);
    Ok(result(evaluate_parsed(&expr, &JsonResolver::new(&resolver(variables)), &XR), requests(&names, variables)))
}

/// `{ text, problems, requests }` – the text is Markdown source
pub fn evaluate_text_json(text: &str, variables: &Json) -> Json {
    let got = evaluate_text_in(text, &JsonResolver::new(&resolver(variables)), &XR);
    Json::Object(vec![
        ("text".to_string(), Json::String(got.text)),
        ("problems".to_string(), problems_json(&got.problems)),
        requests(&text_reads(text), variables),
    ])
}

pub fn message_json(problem: &Json) -> String {
    message(problem.get("code").and_then(Json::as_str).unwrap_or_default(), &problem.get("args").map(Json::strings).unwrap_or_default())
}
