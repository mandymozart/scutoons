//! The XR vectors (server/schema/tables/xr-expr.vectors.json, frozen): what OSCT e7852303's expressions.ts answered
//! before the XR engine moved onto the core.

use super::evaluate::{is_truthy, show_value};
use super::json::{expr_of_json, node_to_json, problem_to_json, value_of_json};
use super::parse::parse_text_in;
use super::*;
use crate::json::{deep_equal, Json};

/// a long text is stored as `{ "$repeat": [[text, times], …] }`
fn unpack(j: &Json) -> Json {
    if let Some(runs) = j.get("$repeat").and_then(Json::as_array) {
        let run = |r: &Json| r.as_array().map(|r| r[0].as_str().unwrap().repeat(r[1].as_f64().unwrap() as usize)).unwrap();
        return Json::String(runs.iter().map(run).collect());
    }
    match j {
        Json::Array(items) => Json::Array(items.iter().map(unpack).collect()),
        Json::Object(entries) => Json::Object(entries.iter().map(|(k, v)| (k.clone(), unpack(v))).collect()),
        other => other.clone(),
    }
}

fn vectors() -> Json {
    unpack(&Json::parse(include_str!("../../../../server/schema/tables/xr-expr.vectors.json")).unwrap())
}

fn cases<'a>(file: &'a Json, key: &str) -> &'a [Json] {
    let cases = file.get(key).unwrap().as_array().unwrap();
    assert!(!cases.is_empty(), "{key}");
    cases
}

fn text<'a>(case: &'a Json, key: &str) -> &'a str {
    case.get(key).unwrap().as_str().unwrap()
}

#[track_caller]
fn same(got: &Json, expect: Option<&Json>, what: &str) {
    assert!(deep_equal(got, expect.unwrap()), "{what}\n   got: {}\nexpect: {}", got.to_string(), expect.unwrap().to_string());
}

/// the answer without its `requests` (they are checked on their own)
fn answer(mut got: Json) -> Json {
    got.remove("requests");
    got
}

fn strings(names: Vec<String>) -> Json {
    Json::Array(names.into_iter().map(Json::String).collect())
}

#[test]
fn the_limits_are_the_dialects() {
    let file = vectors();
    let limit = |key: &str| file.get("limits").unwrap().get(key).unwrap().as_f64().unwrap() as usize;
    assert_eq!([limit("length"), limit("depth"), limit("nodes")], [limits::LENGTH, limits::DEPTH, limits::NODES]);
    assert_eq!([limit("constructs"), limit("string"), limit("text")], [limits::CONSTRUCTS, limits::STRING, XR.text]);
    assert_eq!(STORY.text, 10000);
}

#[test]
fn expressions_and_parsed_trees_answer_as_the_copied_engine() {
    let file = vectors();
    let vars = file.get("variables").unwrap();
    for case in cases(&file, "expressions") {
        let source = text(case, "source");
        same(&xr::parse_json(source), case.get("parse"), source);
        same(&strings(xr::expression_reads(source)), case.get("reads"), source);
        same(&answer(xr::evaluate_json(source, vars)), case.get("evaluate"), source);
        if let (Some(expr), _) = xr::parse(source) {
            assert_eq!(expr_of_json(&json::expr_to_json(&expr)).as_ref(), Ok(&expr), "{source}");
        }
    }
    for case in cases(&file, "trees") {
        let (source, tree) = (text(case, "source"), case.get("expr").unwrap());
        same(&answer(xr::evaluate_tree_json(tree, vars).unwrap()), case.get("evaluate"), source);
        same(&answer(xr::evaluate_tree_json(tree, case.get("other").unwrap()).unwrap()), case.get("otherwise"), source);
    }
}

#[test]
fn texts_answer_as_the_copied_engine() {
    let file = vectors();
    for case in cases(&file, "texts") {
        let source = text(case, "text");
        let parsed = parse_text_in(source, &XR);
        let got = Json::Object(vec![
            ("nodes".to_string(), Json::Array(parsed.nodes.iter().map(node_to_json).collect())),
            ("problems".to_string(), Json::Array(parsed.problems.iter().map(problem_to_json).collect())),
            ("constructs".to_string(), Json::Number(parsed.constructs.into())),
        ]);
        same(&got, case.get("parse"), source);
        same(&strings(xr::text_reads(source)), case.get("reads"), source);
        same(&answer(xr::evaluate_text_json(source, file.get("variables").unwrap())), case.get("evaluate"), source);
    }
}

#[test]
fn values_and_messages_read_as_the_copied_engine() {
    let file = vectors();
    for case in cases(&file, "showValue") {
        let value = value_of_json(case.get("value").unwrap());
        assert_eq!(show_value(&value), text(case, "expect"));
        assert_eq!(Json::Bool(is_truthy(&value)), *case.get("truthy").unwrap(), "{value:?}");
    }
    for case in cases(&file, "messages") {
        assert_eq!(xr::message_json(case.get("problem").unwrap()), text(case, "expect"));
    }
}

/// where the core answers otherwise: pinned, so a change of either side shows
#[test]
fn the_known_differences_are_these() {
    let file = vectors();
    for case in cases(&file, "knownDifferences") {
        let source = case.get("source").and_then(Json::as_str).unwrap_or_default();
        let code = |problems: Vec<ExprProblem>| problems.first().map(|p| Json::String(p.code.clone())).unwrap_or(Json::Null);
        let got = match text(case, "kind") {
            "showValue" => Json::String(show_value(&value_of_json(case.get("value").unwrap()))),
            "parse" => code(xr::parse(source).1),
            "text" => code(parse_text_in(source, &XR).problems),
            "number" => xr::evaluate_json(source, &Json::Null).get("value").unwrap().clone(),
            other => panic!("{other}"),
        };
        same(&got, case.get("core"), text(case, "why"));
        assert!(!deep_equal(&got, case.get("expect").unwrap()), "no difference any more: {}", text(case, "why"));
    }
}

#[test]
fn a_caller_is_asked_once_for_every_variable() {
    let names = |got: Json| got.get("requests").unwrap().strings();
    let some = Json::parse(r#"{"a":false}"#).unwrap();
    assert_eq!(names(xr::evaluate_json("a && b || c.d > b", &some)), ["b"]);
    assert_eq!(names(xr::evaluate_text_json("{a: {b}|{c: x}} {b}", &some)), ["b", "c"]);
    assert_eq!(names(xr::evaluate_tree_json(&json::expr_to_json(&xr::parse("a + b").0.unwrap()), &some).unwrap()), ["b"]);
}

#[test]
fn a_broken_tree_is_refused() {
    for tree in ["null", "{}", r#"{"type":"num","start":0,"end":1}"#, r#"{"type":"binary","op":"**","start":0,"end":1}"#, r#"{"type":"list","start":0,"end":1}"#] {
        assert!(xr::evaluate_tree_json(&Json::parse(tree).unwrap(), &Json::Null).is_err(), "{tree}");
    }
}
