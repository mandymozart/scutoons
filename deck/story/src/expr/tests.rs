//! Shared expression vectors and golden fixtures: parsing, evaluation, diagnostics and ordered reads.

use super::evaluate::{evaluate_expression, evaluate_text, show_value};
use super::json::{
    expr_to_json as expr_json, node_to_json as node_json, problem_to_json as problem_json, value_of_json as value_of,
    value_to_json as value_json, JsonResolver,
};
use super::parse::{parse_expression, parse_text, parse_text_in};
use super::registry::{impl_for, ExprParam, ImplContext, MemberKind, EXPR_FUNCTIONS, EXPR_NAMESPACES};
use super::*;
use crate::json::{deep_equal, Json};

// ── the ASTs as the canonical JSON the vectors carry (the TS generator writes the same shape): the emitters ───
// live in expr/json.rs (the wasm getters' boundary), so the vectors check what the boundary sends ─────────────

// ── the fixture / vectors resolver (the JsonResolver the wasm getters use: an absent key is `Missing` here ───
// and a request there – the requests are ignored by the vector cases, which carry complete maps) ──────────────

fn resolver<'a>(r: Option<&'a Json>) -> JsonResolver<'a> {
    JsonResolver::new(r.unwrap_or(&Json::Null))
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

// ── the wasm boundary (expr/json.rs): the same cases through the JSON getters the space-web exports ───────────

#[test]
fn the_boundary_getters_replay_the_vectors() {
    use super::json::{evaluate_expression_json, evaluate_text_json, parse_expression_json, parse_text_json, show_value_json};
    let file = Json::parse(include_str!("../../../../server/schema/tables/expr.vectors.json")).unwrap();

    for case in file.get("parseExpression").unwrap().as_array().unwrap() {
        assert!(deep_equal(&parse_expression_json(case.get("source").unwrap().as_str().unwrap()), case.get("expect").unwrap()), "{case:?}");
    }
    for case in file.get("parseText").unwrap().as_array().unwrap() {
        assert!(deep_equal(&parse_text_json(case.get("text").unwrap().as_str().unwrap()), case.get("expect").unwrap()), "{case:?}");
    }
    for case in file.get("evaluateText").unwrap().as_array().unwrap() {
        let mut got = evaluate_text_json(case.get("text").unwrap().as_str().unwrap(), case.get("resolver").unwrap_or(&Json::Null));
        got.remove("requests");
        assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}\ngot: {got:?}");
    }
    for case in file.get("evaluateExpression").unwrap().as_array().unwrap() {
        let got = evaluate_expression_json(case.get("source").unwrap().as_str().unwrap(), case.get("resolver").unwrap_or(&Json::Null));
        let expect = case.get("expect").unwrap();
        let expect_missing = expect.get("missing") == Some(&Json::Bool(true));
        assert_eq!(got.get("missing") == Some(&Json::Bool(true)), expect_missing, "{case:?}");
        if !expect_missing {
            assert!(deep_equal(got.get("value").unwrap(), expect.get("value").unwrap()), "{case:?}");
        }
        assert!(deep_equal(got.get("problems").unwrap(), expect.get("problems").unwrap()), "{case:?}");
    }
    // the request channel: a name the map doesn't carry is asked for AND answered Missing at once
    let asked = evaluate_text_json("{missing}", &Json::Object(vec![("names".to_string(), Json::Object(vec![]))]));
    assert!(deep_equal(asked.get("requests").unwrap().get("names").unwrap(), &Json::Array(vec![Json::String("missing".into())])), "{asked:?}");
    let answered = evaluate_text_json("{missing}", &Json::Object(vec![("names".to_string(), Json::Object(vec![("missing".to_string(), Json::Number(7.into()))]))]));
    assert_eq!(answered.get("text").unwrap().as_str().unwrap(), "7");
    for case in file.get("showValue").unwrap().as_array().unwrap() {
        let v = case.get("value").unwrap_or(&Json::Null);
        assert_eq!(show_value_json(v), case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
    }
}

// ── the condition dialect (#1199): OSCT's `when`, read by `crate::variables::holds` ────────────────────────

#[test]
fn the_condition_dialect_is_the_prompt_s_rules_on_a_bare_expression() {
    assert_eq!(CONDITION, PROMPT, "a condition reads the same names under the same rules as a prompt");
    assert!(parse_expression("hasKey && tries > 2").0.is_some(), "a bare expression parses");
    assert!(
        parse_text_in("{a|b}", &CONDITION).problems.iter().any(|p| p.code == "unsupported-list" && p.severity == "error"),
        "no lists in a condition's dialect"
    );
    assert!(parse_text_in(r#"{view == "belief": as PLF sees it|as it is}"#, &CONDITION).problems.is_empty(), "a conditional's own branches still parse");
}
