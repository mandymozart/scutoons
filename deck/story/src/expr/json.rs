//! The wasm / JSON boundary of the expression engine (the space-web `expr_*` getters, #1169): the AST, problems
//! and values in the canonical JSON the vectors carry (server/schema/tables/expr.vectors.json), and the resolver
//! the wasm boundary can carry – plain answers plus the requests a caller still has to answer.
//!
//! Resolver protocol: closures can't cross the boundary, so `evaluate_*_json` runs over a data map shaped like the
//! vectors' `resolver` (`names` keyed `path.to.name`, `calls` keyed `name(argJSON,…)`, `visits` by list index, plus
//! `seed` / `language`). Every lookup whose key is absent answers `Missing` AND is reported under `requests`: the
//! caller resolves those keys with its live callbacks, adds them to the map and calls again until `requests` comes
//! back empty (a request repeated means the callback had no answer – store `null`, which reads as `Missing`). Call
//! keys depend on evaluated arguments, so the loop – not a static pre-pass – is what makes arbitrary resolvers
//! work; each round only adds keys, so it converges (the adapter bounds the rounds anyway).

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::analyse::{analyse_expression, analyse_text, AnalyseOptions};
use super::evaluate::{evaluate_expression, evaluate_text, is_truthy, show_value, ExprResolver};
use super::parse::{parse_expression, parse_text};
use super::registry::{MemberKind, EXPR_FUNCTIONS, EXPR_NAMESPACES};
use super::{BinaryOp, Content, Expr, ExprKind, ExprProblem, NodeKind, Span, TextNode, UnaryOp, Value};
use crate::json::Json;

// ── values ──────────────────────────────────────────────────────────────────────────────────────────────────

/// an `ExprValue` as JSON: `Missing` is `null` inside maps / arg lists (the case level marks it `missing: true`)
pub fn value_to_json(v: &Value) -> Json {
    match v {
        Value::Missing => Json::Null,
        Value::Text(t) => Json::String(t.clone()),
        Value::Number(n) => Json::Number(serde_json::Number::from_f64(*n).unwrap_or_else(|| 0.into())),
        Value::Bool(b) => Json::Bool(*b),
    }
}

/// a JSON value as `ExprValue` (`null` / anything but string / number / bool is `Missing`)
pub fn value_of_json(j: &Json) -> Value {
    match j {
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Number(n.as_f64().unwrap_or_default()),
        Json::String(s) => Value::Text(s.clone()),
        _ => Value::Missing,
    }
}

// ── the ASTs and problems as the canonical JSON (the shape the vectors' `expect` carries) ────────────────────

pub fn expr_to_json(e: &Expr) -> Json {
    let kind = match &e.kind {
        ExprKind::Num(v) => ("num", vec![("value", Json::Number(serde_json::Number::from_f64(*v).unwrap_or_else(|| 0.into())))]),
        ExprKind::Str(v) => ("str", vec![("value", Json::String(v.clone()))]),
        ExprKind::Bool(v) => ("bool", vec![("value", Json::Bool(*v))]),
        ExprKind::Name(path) => ("name", vec![("path", Json::Array(path.iter().map(|p| Json::String(p.clone())).collect()))]),
        ExprKind::Call { name, args } => ("call", vec![("name", Json::String(name.clone())), ("args", Json::Array(args.iter().map(expr_to_json).collect()))]),
        ExprKind::Unary { op, arg } => ("unary", vec![("op", Json::String(op.as_str().into())), ("arg", expr_to_json(arg))]),
        ExprKind::Binary { op, left, right } => ("binary", vec![("op", Json::String(op.as_str().into())), ("left", expr_to_json(left)), ("right", expr_to_json(right))]),
    };
    let mut o = vec![("type".to_string(), Json::String(kind.0.into()))];
    o.extend(kind.1.into_iter().map(|(k, v)| (k.to_string(), v)));
    o.push(("start".to_string(), Json::Number(e.span.start.into())));
    o.push(("end".to_string(), Json::Number(e.span.end.into())));
    Json::Object(o)
}

/// the tree `expr_to_json` wrote, read back
pub fn expr_of_json(j: &Json) -> Result<Expr, String> {
    let field = |key: &str| j.get(key).ok_or_else(|| format!("expression tree: {key} missing"));
    let text = |key: &str| field(key)?.as_str().ok_or_else(|| format!("expression tree: {key} is no text"));
    let offset = |key: &str| field(key)?.as_f64().map(|v| v as usize).ok_or_else(|| format!("expression tree: {key} is no number"));
    let kind = match text("type")? {
        "num" => ExprKind::Num(field("value")?.as_f64().ok_or("expression tree: value is no number")?),
        "str" => ExprKind::Str(text("value")?.to_string()),
        "bool" => ExprKind::Bool(field("value")? == &Json::Bool(true)),
        "name" => ExprKind::Name(field("path")?.strings()),
        "call" => ExprKind::Call {
            name: text("name")?.to_string(),
            args: field("args")?.as_array().unwrap_or_default().iter().map(expr_of_json).collect::<Result<_, _>>()?,
        },
        "unary" => ExprKind::Unary { op: if text("op")? == "-" { UnaryOp::Neg } else { UnaryOp::Not }, arg: Box::new(expr_of_json(field("arg")?)?) },
        "binary" => {
            let op = text("op")?;
            ExprKind::Binary {
                op: BinaryOp::ALL.into_iter().find(|o| o.as_str() == op).ok_or_else(|| format!("expression tree: no operator {op}"))?,
                left: Box::new(expr_of_json(field("left")?)?),
                right: Box::new(expr_of_json(field("right")?)?),
            }
        }
        other => return Err(format!("expression tree: no node {other}")),
    };
    Ok(Expr { span: Span { start: offset("start")?, end: offset("end")? }, kind })
}

pub fn content_to_json(c: &Content) -> Json {
    Json::Object(vec![
        ("start".to_string(), Json::Number(c.span.start.into())),
        ("end".to_string(), Json::Number(c.span.end.into())),
        ("nodes".to_string(), Json::Array(c.nodes.iter().map(node_to_json).collect())),
    ])
}

pub fn node_to_json(n: &TextNode) -> Json {
    let (ty, fields) = match &n.kind {
        NodeKind::Text(v) => ("text", vec![("value", Json::String(v.clone()))]),
        NodeKind::Print(e) => ("print", vec![("expr", expr_to_json(e))]),
        NodeKind::Cond { cond, then, otherwise } => (
            "cond",
            vec![
                ("cond", expr_to_json(cond)),
                ("then", content_to_json(then)),
                ("else", otherwise.as_ref().map(content_to_json).unwrap_or(Json::Null)),
            ],
        ),
        NodeKind::List { kind, index, items } => (
            "list",
            vec![
                ("kind", Json::String(kind.as_str().into())),
                ("index", Json::Number((*index).into())),
                ("items", Json::Array(items.iter().map(content_to_json).collect())),
            ],
        ),
        NodeKind::Bad => ("bad", vec![]),
    };
    let mut o = vec![("type".to_string(), Json::String(ty.into()))];
    o.extend(fields.into_iter().map(|(k, v)| (k.to_string(), v)));
    o.push(("start".to_string(), Json::Number(n.span.start.into())));
    o.push(("end".to_string(), Json::Number(n.span.end.into())));
    Json::Object(o)
}

pub fn problem_to_json(p: &ExprProblem) -> Json {
    let mut o = vec![
        ("code".to_string(), Json::String(p.code.clone())),
        ("severity".to_string(), Json::String(p.severity.into())),
        ("start".to_string(), Json::Number(p.span.start.into())),
        ("end".to_string(), Json::Number(p.span.end.into())),
    ];
    if !p.args.is_empty() {
        o.push(("args".to_string(), Json::Array(p.args.iter().map(|a| Json::String(a.clone())).collect())));
    }
    if let Some(s) = &p.suggestion {
        o.push(("suggestion".to_string(), Json::String(s.clone())));
    }
    Json::Object(o)
}

// ── parse / analyse / evaluate getters (all JSON in, JSON out) ───────────────────────────────────────────────

/// `parseText` (parse.ts): `{ nodes, problems, constructs, lists }`
pub fn parse_text_json(text: &str) -> Json {
    let parsed = parse_text(text);
    Json::Object(vec![
        ("nodes".to_string(), Json::Array(parsed.nodes.iter().map(node_to_json).collect())),
        ("problems".to_string(), Json::Array(parsed.problems.iter().map(problem_to_json).collect())),
        ("constructs".to_string(), Json::Number(parsed.constructs.into())),
        ("lists".to_string(), Json::Number(parsed.lists.into())),
    ])
}

/// `parseExpression` (parse.ts): `{ expr | null, problems }`
pub fn parse_expression_json(source: &str) -> Json {
    let (expr, problems) = parse_expression(source);
    Json::Object(vec![
        ("expr".to_string(), expr.as_ref().map(expr_to_json).unwrap_or(Json::Null)),
        ("problems".to_string(), Json::Array(problems.iter().map(problem_to_json).collect())),
    ])
}

fn analyse_options(options: &Json) -> (Option<Vec<String>>, Option<Vec<String>>) {
    (
        options.get("knownNames").map(Json::strings),
        options.get("knownItems").map(Json::strings),
    )
}

/// `analyseText` / `analyseExpression` (analyse.ts): `options` carries `knownNames` / `knownItems`; a `registry`
/// override is not ported (the callers only narrow names and items).
pub fn analyse_text_json(text: &str, options: &Json) -> String {
    let (names, items) = analyse_options(options);
    serde_json::to_string(&analyse_text(text, &AnalyseOptions { known_names: names.as_deref(), known_items: items.as_deref(), ..Default::default() })).unwrap_or_default()
}

pub fn analyse_expression_json(source: &str, options: &Json) -> String {
    let (names, items) = analyse_options(options);
    serde_json::to_string(&analyse_expression(source, &AnalyseOptions { known_names: names.as_deref(), known_items: items.as_deref(), ..Default::default() })).unwrap_or_default()
}

/// `showValue` (evaluate.ts): a value as the reader sees it
pub fn show_value_json(value: &Json) -> String {
    show_value(&value_of_json(value))
}

/// `isTruthy` (evaluate.ts): 0, "", false, missing are false
pub fn is_truthy_json(value: &Json) -> bool {
    is_truthy(&value_of_json(value))
}

// ── the resolver over a data map, recording the lookups that were not answered ───────────────────────────────

/// the lookup keys an evaluation could not answer from the map (sorted, for a stable diff in the adapter loop)
#[derive(Default)]
pub struct Requests {
    /// `path.to.name`
    pub names: BTreeSet<String>,
    /// `name(argJSON,…)` – the vectors' call key convention
    pub calls: BTreeSet<String>,
    /// list indexes
    pub visits: BTreeSet<usize>,
}

impl Requests {
    fn to_json(&self) -> Json {
        Json::Object(vec![
            ("names".to_string(), Json::Array(self.names.iter().map(|n| Json::String(n.clone())).collect())),
            ("calls".to_string(), Json::Array(self.calls.iter().map(|c| Json::String(c.clone())).collect())),
            ("visits".to_string(), Json::Array(self.visits.iter().map(|i| Json::Number((*i).into())).collect())),
        ])
    }
}

/// `ExprResolver` (evaluate.ts) over the vectors' resolver data shape: an absent key answers `Missing` / 0 like a
/// resolver that has no answer, and is recorded in `requests` so the caller can fill the map and re-run.
pub struct JsonResolver<'a> {
    resolver: &'a Json,
    pub requests: RefCell<Requests>,
}

impl<'a> JsonResolver<'a> {
    pub fn new(resolver: &'a Json) -> Self {
        JsonResolver { resolver, requests: RefCell::new(Requests::default()) }
    }

    fn map(&self, key: &str) -> Option<&'a Json> {
        self.resolver.get(key).filter(|m| m.is_object())
    }
}

impl ExprResolver for JsonResolver<'_> {
    fn name(&self, path: &[String]) -> Value {
        let key = path.join(".");
        match self.map("names").and_then(|m| m.get(&key)) {
            Some(v) => value_of_json(v),
            None => {
                self.requests.borrow_mut().names.insert(key);
                Value::Missing
            }
        }
    }
    fn call(&self, name: &str, args: &[Value]) -> Value {
        // `name(argJSON,…)` – the fixture key convention (`${name}(${JSON.stringify(args).slice(1,-1)})`)
        let args_json = args.iter().map(value_to_json).map(|j| j.to_string()).collect::<Vec<_>>().join(",");
        let key = format!("{name}({args_json})");
        match self.map("calls").and_then(|m| m.get(&key)) {
            Some(v) => value_of_json(v),
            None => {
                self.requests.borrow_mut().calls.insert(key);
                Value::Missing
            }
        }
    }
    fn visit(&self, index: usize) -> f64 {
        match self.map("visits").and_then(|m| m.get(&index.to_string())).and_then(Json::as_f64) {
            Some(v) => v,
            None => {
                self.requests.borrow_mut().visits.insert(index);
                0.0
            }
        }
    }
    fn seed(&self) -> String {
        match self.resolver.get("seed") {
            Some(Json::String(t)) => t.clone(),
            Some(other) => other.to_string(),
            None => String::new(),
        }
    }
    fn language(&self) -> String {
        self.resolver.get("language").and_then(Json::as_str).unwrap_or_default().to_string()
    }
}

/// `evaluateText` over the resolver map: `{ text, problems, visited, requests }` (see the module's protocol note)
pub fn evaluate_text_json(text: &str, resolver: &Json) -> Json {
    let r = JsonResolver::new(resolver);
    let got = evaluate_text(text, &r);
    let requests = r.requests.into_inner();
    Json::Object(vec![
        ("text".to_string(), Json::String(got.text)),
        ("problems".to_string(), Json::Array(got.problems.iter().map(problem_to_json).collect())),
        ("visited".to_string(), Json::Array(got.visited.iter().map(|i| Json::Number((*i).into())).collect())),
        ("requests".to_string(), requests.to_json()),
    ])
}

/// `evaluateExpression` over the resolver map: `{ value | null, missing, problems, requests }`
pub fn evaluate_expression_json(source: &str, resolver: &Json) -> Json {
    let r = JsonResolver::new(resolver);
    let (value, problems) = evaluate_expression(source, &r);
    let requests = r.requests.into_inner();
    Json::Object(vec![
        ("value".to_string(), value_to_json(&value)),
        ("missing".to_string(), Json::Bool(value == Value::Missing)),
        ("problems".to_string(), Json::Array(problems.iter().map(problem_to_json).collect())),
        ("requests".to_string(), requests.to_json()),
    ])
}

// ── the registry as the TS exports it (descriptions and examples included – the golden vector shape omits them) ─

fn text_json(t: super::registry::ExprText) -> Json {
    Json::Object(vec![("de".to_string(), Json::String(t.de.into())), ("en".to_string(), Json::String(t.en.into()))])
}

fn params_json(params: &[super::registry::ExprParam]) -> Json {
    Json::Array(
        params
            .iter()
            .map(|p| Json::Object(vec![("name".to_string(), Json::String(p.name.into())), ("type".to_string(), Json::String(p.ty.as_str().into()))]))
            .collect(),
    )
}

/// `EXPR_FUNCTIONS` + `EXPR_NAMESPACES` (registry.ts) in one document: `{ functions, namespaces }`
pub fn registry_json() -> Json {
    let functions = EXPR_FUNCTIONS
        .iter()
        .map(|f| {
            let mut o = vec![
                ("name".to_string(), Json::String(f.name.into())),
                ("params".to_string(), params_json(f.params)),
            ];
            if f.variadic {
                o.push(("variadic".to_string(), Json::Bool(true)));
            }
            o.push(("result".to_string(), Json::String(f.result.as_str().into())));
            if f.state {
                o.push(("state".to_string(), Json::Bool(true)));
            }
            o.push(("description".to_string(), text_json(f.description)));
            o.push(("example".to_string(), Json::String(f.example.into())));
            Json::Object(o)
        })
        .collect();
    let namespaces = EXPR_NAMESPACES
        .iter()
        .map(|ns| {
            let members = ns
                .members
                .iter()
                .map(|m| {
                    let mut o = vec![
                        ("name".to_string(), Json::String(m.name.into())),
                        ("kind".to_string(), Json::String(if m.kind == MemberKind::Value { "value" } else { "function" }.into())),
                        ("type".to_string(), Json::String(m.ty.as_str().into())),
                    ];
                    if let Some(params) = m.params {
                        o.push(("params".to_string(), params_json(params)));
                    }
                    o.push(("description".to_string(), text_json(m.description)));
                    Json::Object(o)
                })
                .collect();
            Json::Object(vec![
                ("name".to_string(), Json::String(ns.name.into())),
                ("description".to_string(), text_json(ns.description)),
                ("members".to_string(), Json::Array(members)),
            ])
        })
        .collect();
    Json::Object(vec![("functions".to_string(), Json::Array(functions)), ("namespaces".to_string(), Json::Array(namespaces))])
}
