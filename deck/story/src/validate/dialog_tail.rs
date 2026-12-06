//! Free speech-bubble tails (@scutoons/content dialog-tail.ts, owner 2026-10-18): a drawn bubble's tail runs from one
//! point on the bubble's outline (`base`: a side and a place 0 … 1 along it) to a free tip anywhere on – or past –
//! the slice. Two kinds: `speech` = the pointed wedge, `thought` = a chain of circles.

use crate::json::Json;

/// the tail kinds (dialog-tail.ts TAIL_KINDS)
pub const TAIL_KINDS: [&str; 2] = ["speech", "thought"];

/// the bubble sides a tail's base sits on (dialog-tail.ts TAIL_SIDES)
pub const TAIL_SIDES: [&str; 4] = ["top", "right", "bottom", "left"];

/// `isFreeTail` (dialog-tail.ts): a `tail` that is a free one – a known kind, a finite `tip` point, a `base` with a
/// known side and a finite `at`
pub fn is_free_tail(tail: &Json) -> bool {
    let Json::Object(_) = tail else { return false };
    let finite = |v: Option<&Json>| matches!(v, Some(Json::Number(n)) if n.as_f64().is_some_and(|f| f.is_finite()));
    tail.get("kind").and_then(Json::as_str).is_some_and(|k| TAIL_KINDS.contains(&k))
        && tail.get("tip").is_some_and(|tip| finite(tip.get("x")) && finite(tip.get("y")))
        && tail.get("base").is_some_and(|base| {
            base.get("side").and_then(Json::as_str).is_some_and(|s| TAIL_SIDES.contains(&s)) && finite(base.get("at"))
        })
}
