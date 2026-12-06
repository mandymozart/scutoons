//! The pure leaf helpers of the content validator (@scutoons/content validate.ts and the leaf modules it reads),
//! ported for the native `validateNeutral` stack (#1168). Data-only helpers over stored JSON (`json::Json`) or plain
//! strings; `document` composes the kind checks and the neutral/legacy locale orchestration.
//!
//! The canonical cases live in server/schema/tables/validate-leaves.vectors.json (expected values produced by the TS
//! functions, scripts/gen-validate-leaves-vectors.ts); the shared/content validate-leaves-vectors test runs the same
//! file against TS.

pub mod albums;
pub mod anchor;
pub mod characters;
pub mod chapter;
pub mod collage;
pub mod cover;
pub mod dialog_fit;
pub mod dialog_tail;
pub mod document;
pub mod entities;
pub mod frame;
pub mod group;
pub mod kanon;
pub mod map;
pub mod media;
pub mod media_quality;
pub mod recurrence;
pub mod respawn;
pub mod season;
pub mod seasons;
pub mod script;
pub mod slice_edges;
pub mod stuck;
pub mod webtoon;

use crate::json::{Json, Seg};

/// `String(v)` the way `Array.prototype.join` uses it (null → "", an array joins with ',', an object is literal)
pub(crate) fn js_text(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::Bool(b) => b.to_string(),
        Json::Number(_) => value.to_string(),
        Json::String(s) => s.clone(),
        Json::Array(items) => items.iter().map(js_text).collect::<Vec<_>>().join(","),
        Json::Object(_) => "[object Object]".to_string(),
    }
}

/// the `${v}` interpolation of a stored value (JS String()): absent → "undefined", null → "null" – where a TS
/// message interpolates the value itself (`layer ${l.id}`, `season ${season}`)
pub(crate) fn js_display(value: Option<&Json>) -> String {
    match value {
        None => "undefined".to_string(),
        Some(Json::Null) => "null".to_string(),
        Some(v) => js_text(v),
    }
}

/// `textOf` (validate.ts): the text of a dialog / event as one string – an array joins on '\n', a string is itself,
/// anything else is empty
pub fn text_of(value: &Json) -> String {
    match value {
        Json::Array(items) => items.iter().map(js_text).collect::<Vec<_>>().join("\n"),
        Json::String(s) => s.clone(),
        _ => String::new(),
    }
}

/// an event id (validate.ts `EVENT_ID`): letters, digits, - and _, 1 … 64 chars
pub fn is_event_id(value: &Json) -> bool {
    let Some(s) = value.as_str() else { return false };
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// a release date (validate.ts `DATE`): the YYYY-MM-DD shape only, not a real calendar day
pub fn is_date(value: &Json) -> bool {
    let Some(s) = value.as_str() else { return false };
    s.len() == 10 && s.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// a validation finding – the `add(level, path, message)` of the TS checkers (`Problem` in validate.ts /
/// `MapProblem` in map.ts / `FrozenProblem` in seasons.ts); `level` is "error" | "warning" | "info"
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub level: &'static str,
    pub path: Vec<Seg>,
    pub message: String,
    pub diagnostic: Option<crate::expr::analyse::ExprDiagnostic>,
}

impl Problem {
    pub(crate) fn new(level: &'static str, path: Vec<Seg>, message: String) -> Problem {
        Problem { level, path, message, diagnostic: None }
    }
}

/// `path.join('.')` for the messages that name their path (validate.ts checkImagePath: "cover.square is empty")
pub(crate) fn path_dots(path: &[Seg]) -> String {
    path.iter()
        .map(|s| match s {
            Seg::Key(k) => k.clone(),
            Seg::Index(i) => i.to_string(),
        })
        .collect::<Vec<_>>()
        .join(".")
}

/// a finite JS number (the checkers' `isNum`: `typeof v === 'number' && Number.isFinite(v)`)
pub(crate) fn num(value: &Json) -> Option<f64> {
    value.as_f64().filter(|f| f.is_finite())
}

/// an integer (`Number.isInteger`)
pub(crate) fn is_int(value: &Json) -> bool {
    num(value).is_some_and(|f| f.fract() == 0.0)
}

/// JS truthiness: null / false / 0 / NaN / "" are falsy (needed where the TS guards read `v && …`)
pub(crate) fn truthy(value: &Json) -> bool {
    match value {
        Json::Null => false,
        Json::Bool(b) => *b,
        Json::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Json::String(s) => !s.is_empty(),
        Json::Array(_) | Json::Object(_) => true,
    }
}

/// `Number(v)` coercion: null → 0, true → 1, a number itself, a string / array is parsed (`String(v)` first)
pub(crate) fn to_number(value: &Json) -> f64 {
    match value {
        Json::Null => 0.0,
        Json::Bool(b) => f64::from(*b as u8),
        Json::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        other => parse_js_number(&js_text(other)),
    }
}

/// the decimal grammar of `Number(string)` (a sign only on decimals; 0x / 0o / 0b; Infinity); NaN on no match
fn parse_js_number(text: &str) -> f64 {
    let t = text.trim();
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    if let Some(rest) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return u64::from_str_radix(rest, 16).map(|v| v as f64).unwrap_or(f64::NAN);
    }
    if let Some(rest) = t.strip_prefix("0o").or_else(|| t.strip_prefix("0O")) {
        return u64::from_str_radix(rest, 8).map(|v| v as f64).unwrap_or(f64::NAN);
    }
    if let Some(rest) = t.strip_prefix("0b").or_else(|| t.strip_prefix("0B")) {
        return u64::from_str_radix(rest, 2).map(|v| v as f64).unwrap_or(f64::NAN);
    }
    // [+-]? (digits [. digits*] | . digits+) ([eE] [+-]? digits+)?  – then the plain parse (Rust's f64::from_str also
    // accepts "inf" / "nan", which Number() does not, so the grammar is checked first)
    let bytes = t.as_bytes();
    let mut i = 0;
    if matches!(bytes.get(i), Some(b'+') | Some(b'-')) {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let start = *i;
        while matches!(bytes.get(*i), Some(b) if b.is_ascii_digit()) {
            *i += 1;
        }
        *i - start
    };
    let before = digits(&mut i);
    let mut after = 0;
    if matches!(bytes.get(i), Some(b'.')) {
        i += 1;
        after = digits(&mut i);
    }
    if before + after == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(i), Some(b'e') | Some(b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+') | Some(b'-')) {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return f64::NAN;
        }
    }
    if i != t.len() {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// `Math.round` (floor(x + 0.5) – half up toward +∞, Rust's `round` halves away from zero)
pub(crate) fn js_round(value: f64) -> f64 {
    (value + 0.5).floor()
}

/// a char `String.prototype.trim()` strips: the JS WhiteSpace + LineTerminator set. Rust's `is_whitespace`
/// (Unicode White_Space) matches it except NEL U+0085 (whitespace in Rust, not in JS) and BOM U+FEFF
/// (whitespace in JS, not in Rust) – both adjusted here
fn is_js_trim_char(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

/// `String.prototype.trim()` (JS semantics – `str::trim` differs on NEL and BOM)
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_trim_char)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::{get_at, Json, Seg};

    /// the leaf helpers' cases every language runs (server/schema/tables/validate-leaves.vectors.json)
    #[test]
    fn the_validate_leaf_vectors() {
        let file = Json::parse(include_str!("../../../server/schema/tables/validate-leaves.vectors.json")).unwrap();
        // `undefined` is not JSON: a case carries {"undefined": true} where the TS input is absent
        fn input(case: &Json) -> Option<Json> {
            if case.get("undefined") == Some(&Json::Bool(true)) {
                None
            } else {
                case.get("value").cloned()
            }
        }
        fn input_ref<'a>(case: &'a Json) -> Option<&'a Json> {
            if case.get("undefined") == Some(&Json::Bool(true)) {
                None
            } else {
                case.get("value")
            }
        }

        for case in file.get("textOf").unwrap().as_array().unwrap() {
            assert_eq!(text_of(&input(case).unwrap_or(Json::Null)), case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
        for case in file.get("eventId").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(is_event_id(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("date").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(is_date(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("intervalMinutes").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            let expect = case.get("expect").unwrap();
            let expect = expect.as_f64().map(|f| f as i64);
            assert_eq!(recurrence::interval_minutes(&v), expect, "{case:?}");
        }
        for case in file.get("isTimedInterval").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(recurrence::is_timed_interval(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("repeat").unwrap().as_array().unwrap() {
            let v = input_ref(case);
            let expect = case.get("expect").unwrap();
            let problem = expect.get("problem").unwrap();
            let problem = if problem == &Json::Null { None } else { problem.as_str().map(String::from) };
            assert_eq!(recurrence::repeat_problem(v), problem, "problem {case:?}");
            let repeat = recurrence::repeat_of(v);
            assert_eq!(repeat.mode.as_str(), expect.get("repeat").unwrap().get("mode").unwrap().as_str().unwrap(), "repeat {case:?}");
            let every = expect.get("repeat").unwrap().get("every");
            assert_eq!(repeat.every.as_ref().map(|j| j.to_string()), every.map(|j| j.to_string()), "every {case:?}");
        }
        for case in file.get("parseEntityKey").unwrap().as_array().unwrap() {
            let v = input_ref(case).unwrap();
            let got = entities::parse_entity_key(v.as_str().unwrap());
            let expect = case.get("expect").unwrap();
            match (&got, expect) {
                (None, Json::Null) => {}
                (Some(r), Json::Object(_)) => {
                    let field = |name: &str| expect.get(name);
                    assert_eq!(r.kind, field("kind").unwrap().as_str().unwrap(), "kind {case:?}");
                    assert_eq!(r.toon.as_deref(), field("toon").and_then(|v| v.as_str()), "toon {case:?}");
                    assert_eq!(r.number.map(|n| n as i64), field("number").and_then(|v| v.as_f64()).map(|f| f as i64), "number {case:?}");
                    assert_eq!(r.locale.as_deref(), field("locale").and_then(|v| v.as_str()), "locale {case:?}");
                    assert_eq!(r.id.as_deref(), field("id").and_then(|v| v.as_str()), "id {case:?}");
                }
                _ => panic!("{case:?} → {got:?}"),
            }
        }
        for case in file.get("isAnchor").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(anchor::is_anchor(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("anchorFactors").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            let expect = case.get("expect").unwrap();
            let f = anchor::anchor_factors(&v);
            assert_eq!((f.ax, f.ay), (expect.get("ax").unwrap().as_f64().unwrap(), expect.get("ay").unwrap().as_f64().unwrap()), "{case:?}");
        }
        for case in file.get("anchoredRect").unwrap().as_array().unwrap() {
            let rect = case.get("rect").unwrap();
            let f = |name: &str| rect.get(name).and_then(|v| v.as_f64()).unwrap();
            let r = anchor::PercentBox { x: f("x"), y: f("y"), width: f("width"), height: rect.get("height").and_then(|v| v.as_f64()) };
            let anchor = case.get("anchor").cloned().unwrap_or(Json::Null);
            let got = anchor::anchored_rect(&r, &anchor, case.get("height").and_then(|v| v.as_f64()));
            let expect = case.get("expect").unwrap();
            for (got, name) in [(got.left, "left"), (got.top, "top"), (got.width, "width"), (got.height, "height")] {
                assert_eq!(got, expect.get(name).unwrap().as_f64().unwrap(), "{name} {case:?}");
            }
        }
        for case in file.get("isDialogFit").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(dialog_fit::is_dialog_fit(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("dialogFit").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(dialog_fit::dialog_fit(&v), case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
        for case in file.get("isFreeTail").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(dialog_tail::is_free_tail(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("parseFrameRatio").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            let expect = case.get("expect").unwrap();
            let expect = expect.as_array().map(|a| (a[0].as_f64().unwrap(), a[1].as_f64().unwrap()));
            assert_eq!(frame::parse_frame_ratio(&v), expect, "{case:?}");
        }
        for case in file.get("isFrameRatioAllowed").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(frame::is_frame_ratio_allowed(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("frameSliceSize").unwrap().as_array().unwrap() {
            let ratio = case.get("ratio").cloned().unwrap_or(Json::Null);
            let width = case.get("width").and_then(|v| v.as_f64()).unwrap_or(frame::DEFAULT_SLICE_WIDTH);
            let expect = case.get("expect").unwrap();
            let expect = if expect == &Json::Null { None } else { Some((expect.get("width").unwrap().as_f64().unwrap(), expect.get("height").unwrap().as_f64().unwrap())) };
            assert_eq!(frame::frame_slice_size(&ratio, width), expect, "{case:?}");
        }
        for case in file.get("mediaLocaleSegment").unwrap().as_array().unwrap() {
            let v = input(case).unwrap();
            let got = v.as_str().and_then(media::media_locale_segment);
            let expect = case.get("expect").unwrap();
            assert_eq!(got.as_deref(), if expect == &Json::Null { None } else { expect.as_str() }, "{case:?}");
        }
        for case in file.get("mediaPathsWithLocale").unwrap().as_array().unwrap() {
            let data = case.get("data").unwrap();
            let got = media::media_paths_with_locale(data, &[]);
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                let path: Vec<Seg> = e.as_array().unwrap()[0]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|s| match s {
                        Json::Number(n) => Seg::Index(n.as_u64().unwrap() as usize),
                        Json::String(k) => Seg::Key(k.clone()),
                        _ => panic!("{case:?}"),
                    })
                    .collect();
                assert_eq!(&g.0, &path, "path {case:?}");
                assert_eq!(g.1, e.as_array().unwrap()[1].as_str().unwrap(), "value {case:?}");
                assert_eq!(g.2, e.as_array().unwrap()[2].as_str().unwrap(), "locale {case:?}");
                // the path resolves back to the value
                assert_eq!(get_at(data, &g.0).and_then(Json::as_str), Some(g.1.as_str()), "getAt {case:?}");
            }
        }
        for case in file.get("mediaLocaleMessage").unwrap().as_array().unwrap() {
            let got = media::media_locale_message(case.get("value").unwrap().as_str().unwrap(), case.get("locale").unwrap().as_str().unwrap());
            assert_eq!(got, case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
        for case in file.get("isMediaQuality").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(media_quality::is_media_quality(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("placementRespawnProblem").unwrap().as_array().unwrap() {
            let choice = if case.get("undefined") == Some(&Json::Bool(true)) { None } else { case.get("choice") };
            let rule = if case.get("ruleUndefined") == Some(&Json::Bool(true)) {
                respawn::CatalogRule::Unknown
            } else {
                match case.get("rule") {
                    None | Some(Json::Null) => respawn::CatalogRule::Never,
                    Some(r) => respawn::CatalogRule::Rule(r),
                }
            };
            let got = respawn::placement_respawn_problem(choice, rule);
            let expect = case.get("expect").unwrap();
            assert_eq!(got.as_deref(), if expect == &Json::Null { None } else { expect.as_str() }, "{case:?}");
        }
        for case in file.get("resolveCharacterId").unwrap().as_array().unwrap() {
            let got = characters::resolve_character_id(case.get("id").unwrap().as_str().unwrap(), case.get("persona").and_then(|v| v.as_str()));
            let expect = case.get("expect").unwrap();
            assert_eq!((got.character.as_str(), got.persona.as_str()), (expect.get("character").unwrap().as_str().unwrap(), expect.get("persona").unwrap().as_str().unwrap()), "{case:?}");
        }

        // ── cut 2 (#1169): the mid-size leaf batch ──────────────────────────────────────────────────────────
        /// a stored path (`['sequence', 1]`) as Segs
        fn segs(value: &Json) -> Vec<Seg> {
            value
                .as_array()
                .unwrap()
                .iter()
                .map(|s| match s {
                    Json::Number(n) => Seg::Index(n.as_u64().unwrap() as usize),
                    Json::String(k) => Seg::Key(k.clone()),
                    _ => panic!("path segment {s:?}"),
                })
                .collect()
        }
        /// `(level, path, message)` rows (Problem / MapProblem / the collected `add` rows)
        fn problems_eq(got: &[( &'static str, Vec<Seg>, String)], expect: &Json, case: &Json) {
            let expect = expect.as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!(g.0, e.get("level").unwrap().as_str().unwrap(), "level {case:?}");
                assert_eq!(g.1, segs(e.get("path").unwrap()), "path {case:?}");
                assert_eq!(g.2, e.get("message").unwrap().as_str().unwrap(), "message {case:?}");
            }
        }
        let rows = |ps: &[Problem]| ps.iter().map(|p| (p.level, p.path.clone(), p.message.clone())).collect::<Vec<_>>();

        for case in file.get("frozenSequence").unwrap().as_array().unwrap() {
            let season = case.get("season").cloned().unwrap_or(Json::String(String::new()));
            let got = seasons::frozen_sequence_problems(case.get("published"), case.get("edited"), &season);
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!(g.path, segs(e.get("path").unwrap()), "path {case:?}");
                assert_eq!(g.message, e.get("message").unwrap().as_str().unwrap(), "message {case:?}");
            }
        }
        for case in file.get("webtoonSpots").unwrap().as_array().unwrap() {
            let got = webtoon::webtoon_spots(case.get("chapter"));
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!((g.story, g.rep), (e.get("story").unwrap().as_f64().unwrap() as usize, e.get("rep").unwrap().as_f64().unwrap() as usize), "{case:?}");
                assert_eq!(g.path, segs(e.get("path").unwrap()), "path {case:?}");
                assert!(crate::json::deep_equal(g.scene, e.get("scene").unwrap()), "scene {case:?}");
            }
        }
        for case in file.get("stuck").unwrap().as_array().unwrap() {
            let groups = case.get("groups").unwrap().as_array().unwrap();
            let got = stuck::stuck_points(groups);
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!(g.path, segs(e.get("path").unwrap()), "path {case:?}");
                assert_eq!(g.code, e.get("code").unwrap().as_str().unwrap(), "code {case:?}");
                let choices: Vec<Vec<Seg>> = e.get("choices").unwrap().as_array().unwrap().iter().map(segs).collect();
                assert_eq!(g.choices, choices, "choices {case:?}");
                assert_eq!(stuck::stuck_message(g), e.get("message").unwrap().as_str().unwrap(), "message {case:?}");
            }
        }
        for case in file.get("kanonRole").unwrap().as_array().unwrap() {
            let segment = input(case).unwrap_or(Json::Null);
            let got = segment.as_str().and_then(kanon::parse_kanon_subject).map(|s| kanon::kanon_role(&s));
            let expect = case.get("expect").unwrap();
            assert_eq!(got.as_deref(), if expect == &Json::Null { None } else { expect.as_str() }, "{case:?}");
        }
        for case in file.get("kanonProblems").unwrap().as_array().unwrap() {
            let got = kanon::kanon_problems(case.get("text").unwrap().as_str().unwrap(), case.get("role").unwrap().as_str().unwrap());
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!(g.0, e.get("line").unwrap().as_f64().unwrap() as usize, "line {case:?}");
                assert_eq!(g.1, e.get("message").unwrap().as_str().unwrap(), "message {case:?}");
            }
        }
        for case in file.get("checkWorldMap").unwrap().as_array().unwrap() {
            let toons: Option<Vec<String>> = case.get("toons").map(|t| t.strings());
            let languages: Option<Vec<String>> = case.get("languages").map(|l| l.strings());
            let options = map::MapValidateOptions { toons: toons.as_deref(), languages: languages.as_deref() };
            let got = map::check_world_map(case.get("map").unwrap(), options);
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("checkRelatedItems").unwrap().as_array().unwrap() {
            let known: Option<Vec<String>> = case.get("known").map(|k| k.strings());
            let got = albums::check_related_items(input_ref(case), known.as_deref());
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("collageProblems").unwrap().as_array().unwrap() {
            let host = if case.get("host").unwrap().as_str().unwrap() == "score" { collage::CollageHost::Score } else { collage::CollageHost::Slice };
            let got = collage::collage_problems(case.get("pieces"), host, case.get("presets"));
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("gradientProblems").unwrap().as_array().unwrap() {
            let got = collage::gradient_problems(case.get("fill").unwrap(), &[]);
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("colorationProblems").unwrap().as_array().unwrap() {
            let got = collage::coloration_problems(case.get("doc").unwrap());
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("coverLetteringOn").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(cover::cover_lettering_on(&v), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("checkCover").unwrap().as_array().unwrap() {
            let languages: Option<Vec<String>> = case.get("languages").map(|l| l.strings());
            let got = cover::check_cover(case.get("cover").unwrap(), languages.as_deref());
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("groupAxis").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(slice_edges::group_axis(&v).as_str(), case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
        for case in file.get("sliceEdges").unwrap().as_array().unwrap() {
            let group = case.get("group").unwrap();
            let index = case.get("index").unwrap().as_f64().unwrap() as usize;
            let got = slice_edges::slice_edges(group, index);
            let expect = case.get("expect").unwrap();
            for (got, name) in [(got.top, "top"), (got.right, "right"), (got.bottom, "bottom"), (got.left, "left")] {
                assert_eq!(got, expect.get(name).unwrap().as_str().unwrap(), "{name} {case:?}");
            }
        }
        /// an EdgeBox expectation: `{left, top, width, height}` with `height` possibly null
        fn edge_box_eq(got: Option<slice_edges::EdgeBox>, expect: &Json, case: &Json) {
            match (got, expect) {
                (None, Json::Null) => {}
                (Some(b), Json::Object(_)) => {
                    assert_eq!(b.left, expect.get("left").unwrap().as_f64().unwrap(), "left {case:?}");
                    assert_eq!(b.top, expect.get("top").unwrap().as_f64().unwrap(), "top {case:?}");
                    assert_eq!(b.width, expect.get("width").unwrap().as_f64().unwrap(), "width {case:?}");
                    assert_eq!(b.height, expect.get("height").unwrap().as_f64(), "height {case:?}");
                }
                _ => panic!("{case:?} → {got:?}"),
            }
        }
        for case in file.get("dialogBox").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            edge_box_eq(slice_edges::dialog_box(&v), case.get("expect").unwrap(), case);
        }
        for case in file.get("rectBox").unwrap().as_array().unwrap() {
            let anchor = case.get("anchor").cloned().unwrap_or(Json::Null);
            edge_box_eq(slice_edges::rect_box(case.get("rect"), &anchor), case.get("expect").unwrap(), case);
        }
        for case in file.get("crossedEdges").unwrap().as_array().unwrap() {
            let b = case.get("box").unwrap();
            let f = |name: &str| b.get(name).and_then(|v| v.as_f64()).unwrap();
            let box_ = slice_edges::EdgeBox { left: f("left"), top: f("top"), width: f("width"), height: b.get("height").and_then(|v| v.as_f64()) };
            let e = case.get("edges").unwrap();
            let edge = |name: &str| -> &'static str {
                match e.get(name).unwrap().as_str().unwrap() {
                    "open" => "open",
                    "column" => "column",
                    "screen" => "screen",
                    "strip-end" => "strip-end",
                    "group-end" => "group-end",
                    s => panic!("edge {s}"),
                }
            };
            let edges = slice_edges::SliceEdges { top: edge("top"), right: edge("right"), bottom: edge("bottom"), left: edge("left") };
            let got = slice_edges::crossed_edges(&box_, &edges);
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!((g.0, g.1), (e.get("side").unwrap().as_str().unwrap(), e.get("edge").unwrap().as_str().unwrap()), "{case:?}");
            }
        }
        for case in file.get("edgeReason").unwrap().as_array().unwrap() {
            let got = slice_edges::edge_reason(case.get("edge").unwrap().as_str().unwrap(), case.get("side").unwrap().as_str().unwrap());
            assert_eq!(got, case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
        for case in file.get("dialogCollisions").unwrap().as_array().unwrap() {
            let got = slice_edges::dialog_collisions(case.get("group").unwrap());
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!((g.slice, g.dialog, g.by_slice), (e.get("slice").unwrap().as_f64().unwrap() as usize, e.get("dialog").unwrap().as_f64().unwrap() as usize, e.get("bySlice").unwrap().as_f64().unwrap() as usize), "{case:?}");
                assert_eq!(g.by_label, e.get("byLabel").unwrap().as_str().unwrap(), "byLabel {case:?}");
            }
        }
        for case in file.get("estimatedWidth").unwrap().as_array().unwrap() {
            let v = input(case).unwrap_or(Json::Null);
            assert_eq!(dialog_fit::estimated_width(&v), case.get("expect").unwrap().as_f64().unwrap(), "{case:?}");
        }

        // ── cut 4 (#1169): the slice/dialog/event/group check family ──────────────────────────────────────────
        /// owned storage the vector `ctx` borrows from (lists, targets and toon facts)
        #[derive(Default)]
        struct CtxData {
            characters: Vec<String>,
            items: Vec<String>,
            places: Vec<String>,
            toon_places: Vec<String>,
            regions: Vec<String>,
            moods: Vec<String>,
            targets: group::JumpTargets,
            facts: crate::reach::ToonFacts,
        }
        // an absent ctx key is `undefined` in TS = not known (no check) – the lists are only Some when present
        fn ctx_of<'a>(case: &'a Json, data: &'a mut CtxData) -> group::CheckCtx<'a> {
            fn strings(v: Option<&Json>) -> Vec<String> {
                v.map(|x| x.strings()).unwrap_or_default()
            }
            let c = case.get("ctx");
            data.characters = strings(c.and_then(|x| x.get("characters")));
            data.items = strings(c.and_then(|x| x.get("items")));
            data.places = strings(c.and_then(|x| x.get("places")));
            data.toon_places = strings(c.and_then(|x| x.get("toonPlaces")));
            data.regions = strings(c.and_then(|x| x.get("regions")));
            data.moods = strings(c.and_then(|x| x.get("moods")));
            data.targets = group::JumpTargets::default();
            if let Some(t) = c.and_then(|x| x.get("targets")) {
                data.targets.toon = t.get("toon").and_then(Json::as_str).unwrap_or_default().to_string();
                data.targets.toons = t.get("toons").map(|x| x.strings());
                // a null map value = the callback returning null/undefined = unknown (missing key), never a panic
                for (toon, numbers) in t.get("chapters").and_then(Json::entries).unwrap_or(&[]) {
                    if matches!(numbers, Json::Null) {
                        continue;
                    }
                    data.targets.chapters.insert(toon.clone(), numbers.as_array().unwrap().iter().map(|n| n.as_f64().unwrap()).collect());
                }
                for (key, labels) in t.get("labels").and_then(Json::entries).unwrap_or(&[]) {
                    if matches!(labels, Json::Null) {
                        continue;
                    }
                    data.targets.labels.insert(key.clone(), labels.strings());
                }
            }
            data.facts = crate::reach::ToonFacts::default();
            if let Some(f) = c.and_then(|x| x.get("facts")) {
                data.facts.toon = f.get("toon").and_then(Json::as_str).map(str::to_string);
                data.facts.variables = strings(f.get("variables"));
                data.facts.labels = strings(f.get("labels"));
                data.facts.reads = f.get("reads").map(|x| x.strings());
            }
            group::CheckCtx {
                audio: c.and_then(|x| x.get("audio")),
                characters: if c.is_some_and(|x| x.has("characters")) { Some(&data.characters) } else { None },
                cast: c.and_then(|x| x.get("cast")),
                expressions: c.and_then(|x| x.get("expressions")),
                moods: if c.is_some_and(|x| x.has("moods")) { Some(&data.moods) } else { None },
                presets: c.and_then(|x| x.get("presets")),
                items: if c.is_some_and(|x| x.has("items")) { Some(&data.items) } else { None },
                places: if c.is_some_and(|x| x.has("places")) { Some(&data.places) } else { None },
                toon_places: if c.is_some_and(|x| x.has("toonPlaces")) { Some(&data.toon_places) } else { None },
                regions: if c.is_some_and(|x| x.has("regions")) { Some(&data.regions) } else { None },
                item_variants: c.and_then(|x| x.get("itemVariants")),
                item_respawn: c.and_then(|x| x.get("itemRespawn")),
                facts: c.and_then(|x| x.get("facts")).map(|_| &data.facts),
                targets: c.and_then(|x| x.get("targets")).map(|_| &data.targets),
            }
        }
        for case in file.get("checkDialog").unwrap().as_array().unwrap() {
            let got = group::check_dialog(case.get("d").unwrap(), &["dialog".into(), Seg::Index(0)]);
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("checkEvent").unwrap().as_array().unwrap() {
            let mut data = CtxData::default();
            let ctx = ctx_of(case, &mut data);
            let got = group::check_event(case.get("e").unwrap(), &["events".into(), Seg::Index(0)], &ctx, case.get("sliceEvent") == Some(&Json::Bool(true)));
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("checkSlice").unwrap().as_array().unwrap() {
            let mut data = CtxData::default();
            let ctx = ctx_of(case, &mut data);
            let got = group::check_slice(case.get("s").unwrap(), &["slices".into(), Seg::Index(0)], &ctx);
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("checkGroup").unwrap().as_array().unwrap() {
            let mut data = CtxData::default();
            let ctx = ctx_of(case, &mut data);
            let got = group::check_group(case.get("g").unwrap(), &["scenes".into(), Seg::Index(2), "representations".into(), Seg::Index(1)], &ctx);
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for kind in ["checkChapter", "checkSeason", "checkToon", "checkToonIndex", "checkPublishedSequence"] {
            for case in file.get(kind).unwrap().as_array().unwrap() {
                let mut data = CtxData::default();
                let ctx = ctx_of(case, &mut data);
                let doc = case.get("doc").unwrap();
                let locale = case.get("locale").and_then(Json::as_str).unwrap_or("en");
                let got = match kind {
                    "checkChapter" => chapter::check_chapter(doc, locale, &ctx, case.get("ctx").and_then(|c| c.get("seasonStatus"))),
                    "checkSeason" => season::check_season(doc, locale, ctx.items),
                    "checkToon" => season::check_toon(doc, locale),
                    "checkToonIndex" => season::check_toon_index(doc),
                    _ => season::check_published_sequence(doc, case.get("published")),
                };
                problems_eq(&rows(&got), case.get("expect").unwrap(), case);
            }
        }
        for case in file.get("stageProblems").unwrap().as_array().unwrap() {
            let got = group::stage_problems(case.get("g").unwrap());
            let expect = case.get("expect").unwrap().as_array().unwrap();
            assert_eq!(got.len(), expect.len(), "count {case:?}");
            for (g, e) in got.iter().zip(expect.iter()) {
                assert_eq!(g.kind, e.get("kind").unwrap().as_str().unwrap(), "kind {case:?}");
                assert_eq!(g.id, e.get("id").unwrap().as_str().unwrap(), "id {case:?}");
                assert_eq!(g.event, segs(e.get("event").unwrap()), "event {case:?}");
                assert_eq!(g.at, segs(e.get("at").unwrap()), "at {case:?}");
            }
        }

        // ── cut 6 (#1169): the remaining kinds (script / kanon) + the media-locale sweep ─────────────────────
        for case in file.get("checkScript").unwrap().as_array().unwrap() {
            let got = script::check_script(case.get("s").unwrap());
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("checkKanon").unwrap().as_array().unwrap() {
            let got = kanon::check_kanon(case.get("k").unwrap(), case.get("file").unwrap().as_str().unwrap());
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
        for case in file.get("checkMediaLocale").unwrap().as_array().unwrap() {
            let got = media::check_media_locale(case.get("data").unwrap());
            problems_eq(&rows(&got), case.get("expect").unwrap(), case);
        }
    }
}
