//! Shared expression vectors and golden fixtures: parsing, evaluation, diagnostics and ordered reads.

use super::evaluate::{evaluate_expression, evaluate_text, show_value, ExprResolver};
use super::parse::{parse_expression, parse_text};
use super::registry::{impl_for, ExprParam, ImplContext, MemberKind, EXPR_FUNCTIONS, EXPR_NAMESPACES};
use super::*;
use crate::json::{deep_equal, Json};

// ── the ASTs as the canonical JSON the vectors carry (the TS generator writes the same shape) ────────────────

fn expr_json(e: &Expr) -> Json {
    let mut o = vec![("type".to_string(), Json::Null)];
    let kind = match &e.kind {
        ExprKind::Num(v) => {
            o[0].1 = Json::String("num".into());
            vec![("value".to_string(), Json::Number(serde_json::Number::from_f64(*v).unwrap_or_else(|| 0.into())))]
        }
        ExprKind::Str(v) => {
            o[0].1 = Json::String("str".into());
            vec![("value".to_string(), Json::String(v.clone()))]
        }
        ExprKind::Bool(v) => {
            o[0].1 = Json::String("bool".into());
            vec![("value".to_string(), Json::Bool(*v))]
        }
        ExprKind::Name(path) => {
            o[0].1 = Json::String("name".into());
            vec![("path".to_string(), Json::Array(path.iter().map(|p| Json::String(p.clone())).collect()))]
        }
        ExprKind::Call { name, args } => {
            o[0].1 = Json::String("call".into());
            vec![("name".to_string(), Json::String(name.clone())), ("args".to_string(), Json::Array(args.iter().map(expr_json).collect()))]
        }
        ExprKind::Unary { op, arg } => {
            o[0].1 = Json::String("unary".into());
            vec![("op".to_string(), Json::String(op.as_str().into())), ("arg".to_string(), expr_json(arg))]
        }
        ExprKind::Binary { op, left, right } => {
            o[0].1 = Json::String("binary".into());
            vec![("op".to_string(), Json::String(op.as_str().into())), ("left".to_string(), expr_json(left)), ("right".to_string(), expr_json(right))]
        }
    };
    o.extend(kind);
    o.push(("start".to_string(), Json::Number(e.span.start.into())));
    o.push(("end".to_string(), Json::Number(e.span.end.into())));
    Json::Object(o)
}

fn content_json(c: &Content) -> Json {
    Json::Object(vec![
        ("start".to_string(), Json::Number(c.span.start.into())),
        ("end".to_string(), Json::Number(c.span.end.into())),
        ("nodes".to_string(), Json::Array(c.nodes.iter().map(node_json).collect())),
    ])
}

fn node_json(n: &TextNode) -> Json {
    let mut o = vec![("type".to_string(), Json::Null)];
    let fields: Vec<(String, Json)> = match &n.kind {
        NodeKind::Text(v) => {
            o[0].1 = Json::String("text".into());
            vec![("value".to_string(), Json::String(v.clone()))]
        }
        NodeKind::Print(e) => {
            o[0].1 = Json::String("print".into());
            vec![("expr".to_string(), expr_json(e))]
        }
        NodeKind::Cond { cond, then, otherwise } => {
            o[0].1 = Json::String("cond".into());
            vec![
                ("cond".to_string(), expr_json(cond)),
                ("then".to_string(), content_json(then)),
                ("else".to_string(), otherwise.as_ref().map(content_json).unwrap_or(Json::Null)),
            ]
        }
        NodeKind::List { kind, index, items } => {
            o[0].1 = Json::String("list".into());
            vec![
                ("kind".to_string(), Json::String(kind.as_str().into())),
                ("index".to_string(), Json::Number((*index).into())),
                ("items".to_string(), Json::Array(items.iter().map(content_json).collect())),
            ]
        }
        NodeKind::Bad => {
            o[0].1 = Json::String("bad".into());
            vec![]
        }
    };
    o.extend(fields);
    o.push(("start".to_string(), Json::Number(n.span.start.into())));
    o.push(("end".to_string(), Json::Number(n.span.end.into())));
    Json::Object(o)
}

fn problem_json(p: &ExprProblem) -> Json {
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

/// an ExprValue as JSON: `Missing` can't live in JSON – the vectors mark it with `{"missing": true}` at the
/// case level; inside arg lists it shows as `null`
fn value_json(v: &Value) -> Json {
    match v {
        Value::Missing => Json::Null,
        Value::Text(t) => Json::String(t.clone()),
        Value::Number(n) => Json::Number(serde_json::Number::from_f64(*n).unwrap_or_else(|| 0.into())),
        Value::Bool(b) => Json::Bool(*b),
    }
}

fn value_of(j: &Json) -> Value {
    match j {
        Json::Null => Value::Missing,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Number(n.as_f64().unwrap()),
        Json::String(s) => Value::Text(s.clone()),
        _ => Value::Missing,
    }
}

// ── the fixture / vectors resolver (same shape as expr-golden's fixtureResolver) ───────────────────────────

struct VectorResolver<'a> {
    names: Option<&'a Json>,
    calls: Option<&'a Json>,
    visits: Option<&'a Json>,
    seed: String,
    language: String,
}

fn resolver<'a>(r: Option<&'a Json>) -> VectorResolver<'a> {
    VectorResolver {
        names: r.and_then(|r| r.get("names")),
        calls: r.and_then(|r| r.get("calls")),
        visits: r.and_then(|r| r.get("visits")),
        seed: r.and_then(|r| r.get("seed")).map(|s| match s {
            Json::String(t) => t.clone(),
            other => other.to_string(),
        }).unwrap_or_default(),
        language: r.and_then(|r| r.get("language")).and_then(Json::as_str).unwrap_or_default().to_string(),
    }
}

impl ExprResolver for VectorResolver<'_> {
    fn name(&self, path: &[String]) -> Value {
        self.names.and_then(|m| m.get(&path.join("."))).map(value_of).unwrap_or(Value::Missing)
    }
    fn call(&self, name: &str, args: &[Value]) -> Value {
        // `name(argJSON,…)` – the fixture key convention (`${name}(${JSON.stringify(args).slice(1,-1)})`)
        let args_json = args.iter().map(value_json).map(|j| j.to_string()).collect::<Vec<_>>().join(",");
        self.calls.and_then(|m| m.get(&format!("{name}({args_json})"))).map(value_of).unwrap_or(Value::Missing)
    }
    fn visit(&self, index: usize) -> f64 {
        self.visits.and_then(|m| m.get(&index.to_string())).and_then(Json::as_f64).unwrap_or(0.0)
    }
    fn seed(&self) -> String {
        self.seed.clone()
    }
    fn language(&self) -> String {
        self.language.clone()
    }
}

// ── the golden S-expression summary (expr-golden.test.ts `summary`, only over the parse) ───────────────────

fn summary(nodes: &[TextNode]) -> String {
    fn expr(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Num(v) => Json::Number(serde_json::Number::from_f64(*v).unwrap_or_else(|| 0.into())).to_string(),
            ExprKind::Str(v) => Json::String(v.clone()).to_string(),
            ExprKind::Bool(v) => v.to_string(),
            ExprKind::Name(path) => path.join("."),
            ExprKind::Call { name, args } => format!("(call {name}{})", args.iter().map(|a| format!(" {}", expr(a))).collect::<String>()),
            ExprKind::Unary { op, arg } => format!("({} {})", op.as_str(), expr(arg)),
            ExprKind::Binary { op, left, right } => format!("({} {} {})", op.as_str(), expr(left), expr(right)),
        }
    }
    fn content(c: Option<&Content>) -> String {
        match c {
            None => "nil".to_string(),
            Some(c) => format!("[{}]", c.nodes.iter().map(node).collect::<Vec<_>>().join(" ")),
        }
    }
    fn node(n: &TextNode) -> String {
        match &n.kind {
            NodeKind::Text(v) => Json::String(v.clone()).to_string(),
            NodeKind::Print(e) => format!("(print {})", expr(e)),
            NodeKind::Cond { cond, then, otherwise } => format!("(if {} {} {})", expr(cond), content(Some(then)), content(otherwise.as_ref())),
            NodeKind::List { kind, index, items } => {
                format!("({}#{}{})", kind.as_str(), index, items.iter().map(|i| format!(" {}", content(Some(i)))).collect::<String>())
            }
            NodeKind::Bad => "bad".to_string(),
        }
    }
    nodes.iter().map(node).collect::<Vec<_>>().join(" ")
}

// ── the vectors ───────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_expr_vectors() {
    let file = Json::parse(include_str!("../../../../server/schema/tables/expr.vectors.json")).unwrap();

    for case in file.get("parseExpression").unwrap().as_array().unwrap() {
        let (expr, problems) = parse_expression(case.get("source").unwrap().as_str().unwrap());
        let got = Json::Object(vec![
            ("expr".to_string(), expr.as_ref().map(expr_json).unwrap_or(Json::Null)),
            ("problems".to_string(), Json::Array(problems.iter().map(problem_json).collect())),
        ]);
        assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}\ngot: {got:?}");
    }

    for case in file.get("parseText").unwrap().as_array().unwrap() {
        let parsed = parse_text(case.get("text").unwrap().as_str().unwrap());
        let got = Json::Object(vec![
            ("nodes".to_string(), Json::Array(parsed.nodes.iter().map(node_json).collect())),
            ("problems".to_string(), Json::Array(parsed.problems.iter().map(problem_json).collect())),
            ("constructs".to_string(), Json::Number(parsed.constructs.into())),
            ("lists".to_string(), Json::Number(parsed.lists.into())),
        ]);
        assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}\ngot: {got:?}");
    }

    for case in file.get("evaluateText").unwrap().as_array().unwrap() {
        let r = resolver(case.get("resolver"));
        let got = evaluate_text(case.get("text").unwrap().as_str().unwrap(), &r);
        let got = Json::Object(vec![
            ("text".to_string(), Json::String(got.text)),
            ("problems".to_string(), Json::Array(got.problems.iter().map(problem_json).collect())),
            ("visited".to_string(), Json::Array(got.visited.iter().map(|i| Json::Number((*i).into())).collect())),
        ]);
        assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}\ngot: {got:?}");
    }

    for case in file.get("evaluateExpression").unwrap().as_array().unwrap() {
        let r = resolver(case.get("resolver"));
        let (value, problems) = evaluate_expression(case.get("source").unwrap().as_str().unwrap(), &r);
        let expect = case.get("expect").unwrap();
        assert_eq!(value == Value::Missing, expect.get("missing") == Some(&Json::Bool(true)), "missing {case:?}");
        if value != Value::Missing {
            assert!(deep_equal(&value_json(&value), expect.get("value").unwrap()), "{case:?}");
        }
        let got = Json::Array(problems.iter().map(problem_json).collect());
        assert!(deep_equal(&got, expect.get("problems").unwrap()), "{case:?}");
    }

    for case in file.get("showValue").unwrap().as_array().unwrap() {
        let v = if case.get("missing") == Some(&Json::Bool(true)) { Value::Missing } else { value_of(case.get("value").unwrap()) };
        assert_eq!(show_value(&v), case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
    }

    for case in file.get("impls").unwrap().as_array().unwrap() {
        let args: Vec<Value> = case.get("args").unwrap().as_array().unwrap().iter().map(value_of).collect();
        let language = case.get("language").and_then(Json::as_str).unwrap_or("en");
        let seed = case.get("seed").and_then(Json::as_str).unwrap_or("");
        let at = case.get("at").and_then(Json::as_f64).unwrap_or(0.0) as usize;
        let ctx = ImplContext { language, seed, at, show: show_value };
        let got = impl_for(case.get("name").unwrap().as_str().unwrap()).unwrap()(&args, &ctx);
        let expect = case.get("expect").unwrap();
        assert_eq!(got == Value::Missing, expect.get("missing") == Some(&Json::Bool(true)), "missing {case:?}");
        if got != Value::Missing {
            assert!(deep_equal(&value_json(&got), expect.get("value").unwrap()), "{case:?}");
        }
    }

    // the registry the vectors carry (the golden export shape: no descriptions)
    let registry = Json::Object(vec![
        (
            "functions".to_string(),
            Json::Array(
                EXPR_FUNCTIONS
                    .iter()
                    .map(|f| {
                        Json::Object(vec![
                            ("name".to_string(), Json::String(f.name.into())),
                            ("params".to_string(), params_json(f.params)),
                            ("variadic".to_string(), Json::Bool(f.variadic)),
                            ("result".to_string(), Json::String(f.result.as_str().into())),
                            ("state".to_string(), Json::Bool(f.state)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "namespaces".to_string(),
            Json::Array(
                EXPR_NAMESPACES
                    .iter()
                    .map(|ns| {
                        Json::Object(vec![
                            ("name".to_string(), Json::String(ns.name.into())),
                            (
                                "members".to_string(),
                                Json::Array(
                                    ns.members
                                        .iter()
                                        .map(|m| {
                                            Json::Object(vec![
                                                ("name".to_string(), Json::String(m.name.into())),
                                                ("kind".to_string(), Json::String(if m.kind == MemberKind::Value { "value" } else { "function" }.into())),
                                                ("type".to_string(), Json::String(m.ty.as_str().into())),
                                                ("params".to_string(), params_json(m.params.unwrap_or(&[]))),
                                            ])
                                        })
                                        .collect(),
                                ),
                            ),
                        ])
                    })
                    .collect(),
            ),
        ),
    ]);
    assert!(deep_equal(&registry, file.get("registry").unwrap()), "registry");
}

fn params_json(params: &[ExprParam]) -> Json {
    Json::Array(params.iter().map(|p| Json::Object(vec![("name".to_string(), Json::String(p.name.into())), ("type".to_string(), Json::String(p.ty.as_str().into()))])).collect())
}

#[test]
fn shared_analysis_vectors() {
    let vectors = Json::parse(include_str!("../../../../server/schema/tables/expr.vectors.json")).unwrap();
    for key in ["analyseText", "analyseExpression"] {
        for case in vectors.get(key).unwrap().as_array().unwrap() {
            let options = case.get("options").unwrap();
            let names = options.get("knownNames").map(Json::strings);
            let items = options.get("knownItems").map(Json::strings);
            let opts = analyse::AnalyseOptions { known_names: names.as_deref(), known_items: items.as_deref(), ..Default::default() };
            let source = case.get(if key == "analyseText" { "text" } else { "source" }).unwrap().as_str().unwrap();
            let got = if key == "analyseText" { analyse::analyse_text(source, &opts) } else { analyse::analyse_expression(source, &opts) };
            assert_eq!(serde_json::to_value(got).unwrap(), serde_json::from_str::<serde_json::Value>(&case.get("expect").unwrap().to_string()).unwrap(), "{key}: {source:?}");
        }
    }
    for case in vectors.get("didYouMean").unwrap().as_array().unwrap() {
        let word = case.get("word").unwrap().as_str().unwrap();
        let candidates = case.get("candidates").unwrap().strings();
        assert_eq!(serde_json::json!(analyse::did_you_mean(word, candidates.iter().map(String::as_str))), serde_json::from_str::<serde_json::Value>(&case.get("expect").unwrap().to_string()).unwrap());
    }
    for case in vectors.get("editDistance").unwrap().as_array().unwrap() {
        assert_eq!(analyse::edit_distance(case.get("a").unwrap().as_str().unwrap(), case.get("b").unwrap().as_str().unwrap()) as f64, case.get("expect").unwrap().as_f64().unwrap());
    }
    for case in vectors.get("exprMessage").unwrap().as_array().unwrap() {
        let p = case.get("problem").unwrap();
        assert_eq!(analyse::expr_message(p.get("code").unwrap().as_str().unwrap(), &p.get("args").map(Json::strings).unwrap_or_default(), p.get("suggestion").and_then(Json::as_str)), case.get("expect").unwrap().as_str().unwrap());
    }
}

// Golden fixtures assert the analyser's errors and ordered reads as well as parse/eval.

#[test]
fn the_golden_fixtures_parse_and_eval() {
    for (name, text) in [
        ("conditional", include_str!("../../../../shared/content/test/fixtures/expr/conditional.json")),
        ("errors", include_str!("../../../../shared/content/test/fixtures/expr/errors.json")),
        ("escapes", include_str!("../../../../shared/content/test/fixtures/expr/escapes.json")),
        ("functions", include_str!("../../../../shared/content/test/fixtures/expr/functions.json")),
        ("lists", include_str!("../../../../shared/content/test/fixtures/expr/lists.json")),
        ("operators", include_str!("../../../../shared/content/test/fixtures/expr/operators.json")),
        ("print", include_str!("../../../../shared/content/test/fixtures/expr/print.json")),
    ] {
        let fixture = Json::parse(text).unwrap();
        for (i, case) in fixture.get("cases").unwrap().as_array().unwrap().iter().enumerate() {
            let source = case.get("text").unwrap().as_str().unwrap();
            let known = fixture.get("knownNames").map(Json::strings);
            let analysis = analyse::analyse_text(source, &analyse::AnalyseOptions { known_names: known.as_deref(), ..Default::default() });
            let errors: Vec<_> = analysis.errors.iter().map(|e| serde_json::json!({"code": e.code, "severity": e.severity, "start": e.start, "end": e.end, "message": e.message})).collect();
            assert_eq!(serde_json::json!(errors), serde_json::from_str::<serde_json::Value>(&case.get("errors").unwrap().to_string()).unwrap(), "{name} #{i} errors: {source:?}");
            assert_eq!(serde_json::to_value(&analysis.reads).unwrap(), serde_json::from_str::<serde_json::Value>(&case.get("reads").unwrap().to_string()).unwrap(), "{name} #{i} reads: {source:?}");
            let parsed = parse_text(source);
            assert_eq!(summary(&parsed.nodes), case.get("ast").unwrap().as_str().unwrap(), "{name} #{i} ast: {source:?}");
            assert_eq!(parsed.constructs as f64, case.get("constructs").unwrap().as_f64().unwrap(), "{name} #{i} constructs: {source:?}");

            // the fixture resolver is the file's resolver merged with the case's (the case wins each key,
            // like `{...fixture.resolver, ...c.resolver}`)
            let merged = merge_resolvers(fixture.get("resolver"), case.get("resolver"));
            let r = resolver(Some(&merged));
            let got = evaluate_text(source, &r);
            assert_eq!(got.text, case.get("out").unwrap().as_str().unwrap(), "{name} #{i} out: {source:?}");
            let visited: Vec<f64> = got.visited.iter().map(|v| *v as f64).collect();
            let expected_visited: Vec<f64> = case.get("visited").unwrap().as_array().unwrap().iter().filter_map(Json::as_f64).collect();
            assert_eq!(visited, expected_visited, "{name} #{i} visited: {source:?}");
            // Runtime problems exclude diagnostics already found by static analysis.
            let runtime: Vec<String> = got
                .problems
                .iter()
                .filter(|p| !analysis.errors.iter().any(|q| q.code == p.code && q.start == p.span.start))
                .map(|p| format!("{}@{}", p.code, p.span.start))
                .collect();
            let expected_runtime = case.get("runtime").unwrap().strings();
            assert_eq!(runtime, expected_runtime, "{name} #{i} runtime: {source:?}");
        }
    }
}

/// `{...a, ...b}` on the resolver data: `names` / `calls` / `visits` merge key-wise (b wins), `seed` /
/// `language` replace when present
fn merge_resolvers(a: Option<&Json>, b: Option<&Json>) -> Json {
    let mut out: Vec<(String, Json)> = Vec::new();
    for (key, merge) in [("names", true), ("calls", true), ("visits", true), ("seed", false), ("language", false)] {
        let (av, bv) = (a.and_then(|j| j.get(key)), b.and_then(|j| j.get(key)));
        match (av, bv) {
            (_, Some(v)) if !merge => out.push((key.to_string(), v.clone())),
            (Some(_), Some(b)) if merge => {
                let mut entries = av.unwrap().entries().unwrap().to_vec();
                for (k, v) in b.entries().unwrap() {
                    if let Some(slot) = entries.iter_mut().find(|(ek, _)| ek == k) {
                        slot.1 = v.clone();
                    } else {
                        entries.push((k.clone(), v.clone()));
                    }
                }
                out.push((key.to_string(), Json::Object(entries)));
            }
            (Some(v), _) => out.push((key.to_string(), v.clone())),
            (None, Some(v)) => out.push((key.to_string(), v.clone())),
            (None, None) => {}
        }
    }
    Json::Object(out)
}
