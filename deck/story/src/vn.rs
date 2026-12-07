//! The VN script's logic as pure functions (@scutoons/content vn-script.ts, #1169): the reader's runner, the
//! creator's forms and the validator read the same rules. A group's `events` is its script; `label` events are
//! named points in it, a divert continues there (no page change); jumpTo is navigation only (another group /
//! chapter, or a random one). The `if` expression form is not here – the wasm adapter evaluates it through
//! `expr_evaluate_expression` (closures can't cross the boundary; the simple variable–op–value test is below).

use crate::json::Json;
use crate::validate::{js_text, to_number, truthy};

/// is this `if` an expression (`{ expr }`, the advanced form) rather than the simple variable–op–value test?
pub fn is_expr_condition(condition: &Json) -> bool {
    condition.get("expr").and_then(Json::as_str).is_some()
}

/// does the reader's state pass the simple test? `value` = what `get(condition.variable)` answered (`null` =
/// missing). Numbers compare as numbers, `set` / `unset` = has a value at all; an unknown op passes. The
/// expression form is never answered here (the caller checks `is_expr_condition` first).
pub fn test_condition(condition: &Json, value: &Json) -> bool {
    let Some(variable) = condition.get("variable").and_then(Json::as_str) else {
        return true;
    };
    if variable.is_empty() {
        return true;
    }
    let has = match value {
        Json::Null => false,
        Json::String(s) => !s.is_empty(),
        _ => true,
    };
    let op = condition.get("op").and_then(Json::as_str).unwrap_or_default();
    match op {
        "set" => has,
        "unset" => !has,
        "==" | "!=" | "<" | "<=" | ">" | ">=" => {
            let a = to_number(value);
            let b_value = condition.get("value");
            let b = b_value.map(to_number).unwrap_or(f64::NAN);
            // `numeric` in vn-script.ts: both sides finite numbers and a written compare value (not '' / absent)
            let written_value = !matches!(b_value, None | Some(Json::Null)) && !matches!(b_value, Some(Json::String(s)) if s.is_empty());
            let numeric = has && a.is_finite() && b.is_finite() && written_value;
            match (op, numeric) {
                ("==", true) => a == b,
                ("!=", true) => a != b,
                ("==", false) => js_text(value) == b_value.map(js_text).unwrap_or_default(),
                ("!=", false) => js_text(value) != b_value.map(js_text).unwrap_or_default(),
                ("<", n) => n && a < b,
                ("<=", n) => n && a <= b,
                (">", n) => n && a > b,
                (">=", n) => n && a >= b,
                _ => true,
            }
        }
        _ => true,
    }
}

/// a choice's actions as a list (one action or several) – an array keeps its truthy members, a single truthy
/// action wraps in a list
pub fn actions_of(on_select: Option<&Json>) -> Vec<Json> {
    match on_select {
        Some(Json::Array(list)) => list.iter().filter(|a| truthy(a)).cloned().collect(),
        Some(one) if truthy(one) => vec![one.clone()],
        _ => vec![],
    }
}

/// the index of the named point `name` in a script (-1 when there is none)
pub fn label_index(events: Option<&Json>, name: &str) -> f64 {
    events
        .and_then(Json::as_array)
        .and_then(|events| {
            events
                .iter()
                .position(|e| e.get("type").and_then(Json::as_str) == Some("label") && e.get("params").and_then(|p| p.get("name")).and_then(Json::as_str) == Some(name))
        })
        .map(|i| i as f64)
        .unwrap_or(-1.0)
}

/// every named point of a script, in order
pub fn script_labels(events: Option<&Json>) -> Vec<String> {
    events
        .and_then(Json::as_array)
        .map(|events| {
            events
                .iter()
                .filter(|e| e.get("type").and_then(Json::as_str) == Some("label"))
                .filter_map(|e| e.get("params").and_then(|p| p.get("name")).and_then(Json::as_str))
                .filter(|name| !name.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// The toon a jump target leads into: a chapter target's `toon`, a `type: 'toon'` target's `value`, else `here`.
pub fn target_toon(target: &Json, here: &str) -> String {
    if target.get("type").and_then(Json::as_str) == Some("chapter") {
        if let Some(toon) = target.get("toon").and_then(Json::as_str).filter(|t| !t.is_empty()) {
            return toon.to_string();
        }
    }
    if target.get("type").and_then(Json::as_str) == Some("toon") {
        if let Some(value) = target.get("value").and_then(Json::as_str).filter(|v| !v.is_empty()) {
            return value.to_string();
        }
    }
    here.to_string()
}

/// a chapter target into another toon than `here` (an unknown `here`: any chapter target that names a toon)
pub fn into_other_toon(target: &Json, here: Option<&str>) -> bool {
    target.get("type").and_then(Json::as_str) == Some("chapter")
        && target.get("toon").and_then(Json::as_str).is_some_and(|toon| !toon.is_empty() && Some(toon) != here)
}

/// a random group label from `anyOf`, never `current` (unless it is the only one); none when the list is empty.
/// `rand` = the caller's [0,1) draw (`Math.random` – randomness stays periphery).
pub fn pick_jump_label(any_of: Option<&Json>, current: Option<&str>, rand: f64) -> Option<String> {
    let all: Vec<&str> = any_of
        .and_then(Json::as_array)?
        .iter()
        .filter_map(Json::as_str)
        .filter(|l| !l.is_empty())
        .collect();
    if all.is_empty() {
        return None;
    }
    let others: Vec<&str> = all.iter().copied().filter(|l| Some(*l) != current).collect();
    let from = if others.is_empty() { &all } else { &others };
    let at = (rand * from.len() as f64).floor().min((from.len() - 1) as f64).max(0.0) as usize;
    Some(from[at].to_string())
}

/// minutes since midnight as a clock: 330 → "5:30", 1445 → "0:05" (texts: `{clock(t)}`, the expression registry)
pub fn format_clock(minutes: f64) -> String {
    let m = (minutes.round() as i64).rem_euclid(1440);
    format!("{}:{:02}", m / 60, m % 60)
}
