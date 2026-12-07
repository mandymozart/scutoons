//! Places where a reader could get stuck (@scutoons/content stuck.ts, owner 2026-10-06): a question whose choices can
//! ALL be hidden (every addChoice before its showChoices has an `if`) – one choice must be unconditional.

use crate::json::{Json, Seg};

/// an event that runs only if its test holds (stuck.ts `isConditional`, reach.ts's rule kept local there too)
fn is_conditional(e: &Json) -> bool {
    let Some(c) = e.get("if") else { return false };
    let has = |key: &str, blank_ok: bool| {
        c.get(key).and_then(Json::as_str).is_some_and(|s| if blank_ok { !s.trim().is_empty() } else { !s.is_empty() })
    };
    has("variable", false) || has("expr", true)
}

/// a question's place and its choices (each choice's path, conditional)
pub type Question = (Vec<Seg>, Vec<(Vec<Seg>, bool)>);

/// a question of one event list (stuck.ts `questionsOf`): the choices since the last question (or an unconditional
/// divert / jumpTo) and the showChoices that asks – as `(at, [(choice path, conditional)])` rows, in script order
pub fn questions_of(events: &[Json], base: &[Seg]) -> Vec<Question> {
    let mut out = Vec::new();
    let mut choices: Vec<(Vec<Seg>, bool)> = Vec::new();
    for (i, e) in events.iter().enumerate() {
        if !e.is_object() {
            continue;
        }
        let mut at = base.to_vec();
        at.push(Seg::Index(i));
        match e.get("type").and_then(Json::as_str) {
            Some("divert") | Some("jumpTo") if !is_conditional(e) => choices = Vec::new(),
            Some("addChoice") => choices.push((at, is_conditional(e))),
            Some("showChoices") => {
                out.push((at, std::mem::take(&mut choices)));
            }
            _ => {}
        }
    }
    out
}

/// the event lists of a group (stuck.ts `eventListsOf`): its script, each slice's events, each placed item's taps –
/// `(events, path)` rows
pub fn event_lists_of<'a>(group: &'a Json, base: &[Seg]) -> Vec<(&'a [Json], Vec<Seg>)> {
    let mut lists: Vec<(&'a [Json], Vec<Seg>)> = Vec::new();
    if !group.is_object() {
        return lists;
    }
    if let Some(events) = group.get("events").and_then(Json::as_array) {
        let mut path = base.to_vec();
        path.push("events".into());
        lists.push((events, path));
    }
    for (si, s) in group.get("slices").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
        if !s.is_object() {
            continue;
        }
        if let Some(events) = s.get("events").and_then(Json::as_array) {
            let mut path = base.to_vec();
            path.extend([Seg::from("slices"), Seg::Index(si), Seg::from("events")]);
            lists.push((events, path));
        }
        for (k, item) in s.get("items").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
            if let Some(events) = item.get("events").and_then(Json::as_array).filter(|_| item.is_object()) {
                let mut path = base.to_vec();
                path.extend([Seg::from("slices"), Seg::Index(si), Seg::from("items"), Seg::Index(k), Seg::from("events")]);
                lists.push((events, path));
            }
        }
    }
    lists
}

/// a stuck point (stuck.ts `StuckPoint`); `code` is "all-choices-hidden"
#[derive(Clone, Debug, PartialEq)]
pub struct StuckPoint {
    /// where – the showChoices (groups.g.events.i / groups.g.slices.s.events.i / … items.k.events.i, `webtoon`-based)
    pub path: Vec<Seg>,
    pub code: &'static str,
    /// the conditional choices' paths
    pub choices: Vec<Vec<Seg>>,
}

/// `stuckPoints` (stuck.ts): every place in these groups (a chapter's, scenes in place of their refs) where the reader
/// could get stuck
pub fn stuck_points(groups: &[Json]) -> Vec<StuckPoint> {
    let mut out = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        for (events, path) in event_lists_of(g, &[Seg::from("webtoon"), Seg::Index(gi)]) {
            for (at, choices) in questions_of(events, &path) {
                if !choices.is_empty() && choices.iter().all(|(_, conditional)| *conditional) {
                    out.push(StuckPoint {
                        path: at,
                        code: "all-choices-hidden",
                        choices: choices.into_iter().map(|(path, _)| path).collect(),
                    });
                }
            }
        }
    }
    out
}

/// `stuckMessage` (stuck.ts): the message of a stuck point (validation, the Flow graph's tooltip) – verbatim
pub fn stuck_message(p: &StuckPoint) -> String {
    match p.code {
        "all-choices-hidden" => "every choice of this question has a condition – all of them can be hidden at once, so the reader may get no choice: give one choice no condition (e.g. \"Go on\")".to_string(),
        _ => String::new(),
    }
}
