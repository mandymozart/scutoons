//! Season sequence positions (@scutoons/content seasons.ts): `/<toon>/season/S/chapter/K` resolves by position in the
//! season's stored `sequence` (counting every entry with a number ≠ 0, drafts and coming-soon too). The validator's
//! leaf is `frozenSequenceProblems`: once published, a listed chapter keeps its position (printed addresses).

use crate::json::{Json, Seg};
use super::{js_display, js_text, to_number};

/// a sequence entry's chapter number (seasons.ts `asNumber`): `Number(item.number)` an integer and its text non-blank
fn as_number(item: &Json) -> Option<f64> {
    let number = item.get("number")?;
    if js_text(number).trim().is_empty() {
        return None;
    }
    let n = to_number(number);
    (n.is_finite() && n.fract() == 0.0).then_some(n)
}

/// `isPrologue` (progress.ts): chapter 0 is the prologue – never counted
fn is_prologue(n: f64) -> bool {
    n == 0.0
}

/// `countedChapters` (seasons.ts): the chapters a season counts, in position order (index 0 = position 1)
fn counted_chapters(sequence: &[Json]) -> Vec<f64> {
    sequence.iter().filter_map(|item| as_number(item).filter(|n| !is_prologue(*n))).collect()
}

/// `listedSomewhere` (seasons.ts): published (or no status) or coming-soon in any locale – a draft everywhere is not
fn listed_somewhere(status: Option<&Json>) -> bool {
    match status {
        None | Some(Json::Null) => true,
        Some(Json::String(s)) => s != "draft",
        Some(Json::Object(entries)) => entries.is_empty() || entries.iter().any(|(_, v)| v.as_str() != Some("draft")),
        // a scalar status is no locale map: Object.values gives [], so it is listed
        Some(_) => true,
    }
}

/// a sequence problem (seasons.ts `FrozenProblem`)
#[derive(Clone, Debug, PartialEq)]
pub struct FrozenProblem {
    /// the entry in the edited sequence (`['sequence', i]`), or `['sequence']` for a removed chapter
    pub path: Vec<Seg>,
    pub message: String,
}

/**
 * `frozenSequenceProblems` (seasons.ts): compared with the last published version of a season, every chapter that was
 * listed there keeps its position. `season` names the season in the messages ('' → "season").
 */
pub fn frozen_sequence_problems(published: Option<&Json>, edited: Option<&Json>, season: &Json) -> Vec<FrozenProblem> {
    let (Some(published), Some(edited)) = (published, edited) else { return Vec::new() };
    let (Some(published), Some(edited)) = (published.as_array(), edited.as_array()) else { return Vec::new() };
    let mut out = Vec::new();
    let before = counted_chapters(published);
    let after = counted_chapters(edited);
    // `season === '' ? 'season' : `season ${season}`` – a null season interpolates as "season null"
    let at = if season.as_str() == Some("") { "season".to_string() } else { format!("season {}", js_display(Some(season))) };
    for item in published {
        let Some(n) = as_number(item).filter(|n| !is_prologue(*n)) else { continue };
        if !listed_somewhere(item.get("status")) {
            continue;
        }
        let was = before.iter().position(|x| *x == n).map(|i| i + 1).unwrap_or(0);
        let now = after.iter().position(|x| *x == n).map(|i| i + 1).unwrap_or(0);
        if now == was {
            continue;
        }
        if now == 0 {
            out.push(FrozenProblem {
                path: vec!["sequence".into()],
                message: format!(
                    "chapter {n} ({at}, position {was}) is published and was removed – a listed chapter keeps its place (printed /season/…/chapter/{was} addresses); set it to draft instead"
                ),
            });
            continue;
        }
        let index = edited.iter().position(|e| as_number(e) == Some(n)).unwrap_or(0);
        out.push(FrozenProblem {
            path: vec!["sequence".into(), index.into()],
            message: format!(
                "chapter {n} moved from position {was} to {now} of the {at} – a published / coming-soon chapter keeps its position (printed /season/…/chapter/{was} addresses); add new chapters at the end"
            ),
        });
    }
    out
}
