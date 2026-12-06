//! The pure leaf helpers of the content validator (@scutoons/content validate.ts and the leaf modules it reads),
//! ported for the native `validateNeutral` stack (#1168). Data-only helpers over stored JSON (`json::Json`) or plain
//! strings; the `validateFile` orchestration itself is a later cut.
//!
//! The canonical cases live in server/schema/tables/validate-leaves.vectors.json (expected values produced by the TS
//! functions, scripts/gen-validate-leaves-vectors.ts); the shared/content validate-leaves-vectors test runs the same
//! file against TS.

pub mod anchor;
pub mod characters;
pub mod dialog_fit;
pub mod dialog_tail;
pub mod entities;
pub mod frame;
pub mod kanon;
pub mod media;
pub mod media_quality;
pub mod recurrence;
pub mod respawn;

use crate::json::Json;

/// `String(v)` the way `Array.prototype.join` uses it (null → "", an array joins with ',', an object is literal)
fn js_text(value: &Json) -> String {
    match value {
        Json::Null => String::new(),
        Json::Bool(b) => b.to_string(),
        Json::Number(_) => value.to_string(),
        Json::String(s) => s.clone(),
        Json::Array(items) => items.iter().map(js_text).collect::<Vec<_>>().join(","),
        Json::Object(_) => "[object Object]".to_string(),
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
    }
}
