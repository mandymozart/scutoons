//! Chapter checks and chapter-wide diagnostics from validate.ts. Paths retain the story representation location.
//! Kept with its private sub-checks so chapter-wide collector ordering can be compared directly with TS.
use super::group::{check_group, CheckCtx};
use super::webtoon::{webtoon_spots, WebtoonSpot};
use super::{is_date, is_int, js_display, truthy, Problem};
use crate::json::{Json, Seg};
use crate::reach::{
    ask_variable, chapter_reach, fact_key, fact_names, similar_variable, Reach, ToonFacts,
};
use std::collections::HashMap;

fn emit(out: &mut Vec<Problem>, level: &'static str, path: Vec<Seg>, message: impl Into<String>) {
    out.push(Problem::new(level, path, message.into()));
}
fn at(base: &[Seg], tail: &[Seg]) -> Vec<Seg> {
    [base, tail].concat()
}
// TS assumes audio lists are arrays (otherwise it throws); malformed scalars are empty here, not a Rust panic.
fn list(v: Option<&Json>) -> &[Json] {
    v.and_then(Json::as_array).unwrap_or(&[])
}
fn string(v: Option<&Json>) -> Option<&str> {
    v.and_then(Json::as_str)
}

// JS strict equality on stored values: numeric representation is immaterial, objects compare by identity.
pub(super) fn same(a: Option<&Json>, b: Option<&Json>) -> bool {
    match (a, b) {
        (Some(Json::Number(x)), Some(Json::Number(y))) => x.as_f64() == y.as_f64(),
        (Some(x @ (Json::Array(_) | Json::Object(_))), Some(y)) => std::ptr::eq(x, y),
        _ => a == b,
    }
}

/// `checkChapter`: `season_status` preserves absent (unknown) versus null (not in the season).
pub fn check_chapter(
    ch: &Json,
    locale: &str,
    ctx: &CheckCtx,
    season_status: Option<&Json>,
) -> Vec<Problem> {
    let mut out = Vec::new();
    if !ch.is_object() {
        emit(&mut out, "error", vec![], "chapter file must be an object");
        return out;
    }
    for key in ["title", "author", "description", "thumbnail"] {
        if string(ch.get(key)).is_none() {
            emit(
                &mut out,
                "error",
                vec![key.into()],
                format!("{key} must be a string"),
            );
        }
    }
    if string(ch.get("title")).is_some_and(|s| s.trim().is_empty()) {
        emit(&mut out, "warning", vec!["title".into()], "title is empty");
    }
    if ch.get("highlight").is_some_and(|v| {
        !string(Some(v))
            .is_some_and(|s| ["fireflies", "alienflies", "specks", "trails"].contains(&s))
    }) {
        emit(
            &mut out,
            "error",
            vec!["highlight".into()],
            "highlight must be one of fireflies, alienflies, specks, trails",
        );
    }
    if !ch.get("number").is_some_and(is_int) {
        emit(
            &mut out,
            "error",
            vec!["number".into()],
            "number must be an integer",
        );
    }
    super::season::check_language(&mut out, ch.get("language"), locale, true);
    if !ch.get("release").is_some_and(is_date) {
        emit(
            &mut out,
            "error",
            vec!["release".into()],
            "release must be a date YYYY-MM-DD",
        );
    }
    if ch.has("status") && !super::season::is_status(ch.get("status")) {
        emit(
            &mut out,
            "error",
            vec!["status".into()],
            "status must be one of published, draft, coming-soon",
        );
    }
    if season_status == Some(&Json::Null) {
        emit(&mut out, "error", vec!["status".into()], format!("the {locale} season has no entry for this chapter – every chapter must belong to a season"));
    } else if season_status.is_some() && ch.has("status") && !same(ch.get("status"), season_status)
    {
        emit(&mut out, "warning", vec!["status".into()], format!("status \"{}\" differs from the season (\"{}\"), which is the source – saving aligns it", js_display(ch.get("status")), js_display(season_status)));
    }
    if ch.has("published") {
        emit(
            &mut out,
            "info",
            vec!["published".into()],
            "published is no longer used (the season status is the source) – saving removes it",
        );
    }
    if let Some(k) = ch.get("keyvisual") {
        if k.as_str().is_some() {
            emit(
                &mut out,
                "error",
                vec!["keyvisual".into()],
                "keyvisual must be an object { image, video? } (string form is outdated)",
            );
        } else if !k.is_object() || string(k.get("image")).is_none() {
            emit(
                &mut out,
                "error",
                vec!["keyvisual".into(), "image".into()],
                "keyvisual.image is missing",
            );
        }
    }
    if let Some(audio) = ch.get("audio") {
        let music = audio.get("music");
        let tracks = list(music.and_then(|m| m.get("tracks")));
        let samples = list(audio.get("sampleLibrary"));
        let duplicates = |xs: &[Json]| {
            xs.iter()
                .enumerate()
                .any(|(i, t)| xs[..i].iter().any(|u| same(u.get("id"), t.get("id"))))
        };
        if duplicates(tracks) {
            emit(
                &mut out,
                "error",
                vec!["audio".into(), "music".into(), "tracks".into()],
                "music track ids must be unique",
            );
        }
        for (i, t) in tracks.iter().enumerate() {
            let path = vec!["audio".into(), "music".into(), "tracks".into(), i.into()];
            if string(t.get("id")).is_none() || string(t.get("path")).is_none() {
                emit(&mut out, "error", path.clone(), "track needs id and path");
            }
            check_audio_variants(&mut out, t, &path);
        }
        if let Some(default) = music
            .and_then(|m| m.get("defaultTrack"))
            .filter(|v| truthy(v))
        {
            if !tracks.iter().any(|t| same(t.get("id"), Some(default))) {
                emit(
                    &mut out,
                    "error",
                    vec!["audio".into(), "music".into(), "defaultTrack".into()],
                    "defaultTrack is not one of the tracks",
                );
            }
        }
        if duplicates(samples) {
            emit(
                &mut out,
                "error",
                vec!["audio".into(), "sampleLibrary".into()],
                "sample ids must be unique",
            );
        }
        for (i, t) in samples.iter().enumerate() {
            check_audio_variants(
                &mut out,
                t,
                &["audio".into(), "sampleLibrary".into(), i.into()],
            );
        }
    }
    let spots = webtoon_spots(Some(ch));
    if spots.is_empty() {
        emit(
            &mut out,
            "error",
            vec!["scenes".into()],
            "chapter needs at least one webtoon scene",
        );
    } else {
        let group_ctx = CheckCtx {
            audio: ch.get("audio"),
            ..*ctx
        };
        for spot in &spots {
            out.extend(check_group(spot.scene, &spot.path, &group_ctx));
        }
        check_chains(&mut out, &spots);
        check_reach(&mut out, &spots, ctx.facts);
        if let Some(facts) = ctx.facts {
            check_variable_names(&mut out, &spots, facts);
        }
        check_ids(&mut out, &spots);
    }
    out
}

fn check_audio_variants(out: &mut Vec<Problem>, t: &Json, path: &[Seg]) {
    let Some(v) = t.get("variants") else { return };
    if !v.is_object() {
        emit(
            out,
            "error",
            at(path, &["variants".into()]),
            "variants must be { low?, medium?, high? } (96k / 128k / 320k files)",
        );
        return;
    }
    for (level, file) in v.entries().unwrap() {
        let p = at(path, &["variants".into(), level.as_str().into()]);
        if !["low", "medium", "high"].contains(&level.as_str()) {
            emit(
                out,
                "error",
                p,
                format!("unknown quality level \"{level}\" (low, medium, high)"),
            );
        } else if !file.as_str().is_some_and(|s| !s.is_empty()) {
            emit(
                out,
                "error",
                p,
                format!("variants.{level} is missing (an .mp3 on the CDN)"),
            );
        } else if ![".mp3", ".m4a", ".aac", ".ogg", ".opus", ".wav"]
            .iter()
            .any(|e| file.as_str().unwrap().to_ascii_lowercase().ends_with(e))
        {
            emit(
                out,
                "warning",
                p,
                format!("variants.{level} is not an audio path (.mp3 …)"),
            );
        }
    }
}
fn check_chains(out: &mut Vec<Problem>, spots: &[WebtoonSpot]) {
    let mut seen = HashMap::new();
    for (i, s) in spots.iter().enumerate() {
        if let Some(id) = string(s.scene.get("id")).filter(|s| !s.is_empty()) {
            if let Some(first) = seen.get(id) {
                emit(out, "error", at(&s.path, &["id".into()]), format!("webtoon scene id \"{id}\" is taken by webtoon scene {} – ids are unique in a chapter", first + 1));
            } else {
                seen.insert(id, i);
            }
        }
        if s.scene.get("continues") == Some(&Json::Bool(true)) && i == spots.len() - 1 {
            emit(
                out,
                "error",
                at(&s.path, &["continues".into()]),
                "the chapter's last webtoon scene can't continue (nothing follows it on the page)",
            );
        }
    }
}
fn doc(path: &[Seg], spots: &[WebtoonSpot]) -> Vec<Seg> {
    match path {
        [Seg::Key(k), Seg::Index(i), rest @ ..] if k == "webtoon" => at(&spots[*i].path, rest),
        _ => path.to_vec(),
    }
}
fn check_reach(out: &mut Vec<Problem>, spots: &[WebtoonSpot], facts: Option<&ToonFacts>) {
    let groups: Vec<Json> = spots.iter().map(|s| s.scene.clone()).collect();
    let r = chapter_reach(&groups, facts);
    for (gi, reach) in r.groups.iter().enumerate() {
        if *reach == Reach::Unreachable {
            emit(out, "warning", spots[gi].path.clone(), "unreachable: nothing leads to this webtoon scene (no jump to its id, and the content before it always leaves or never finishes)");
        }
    }
    for (gi, xs) in r.slices.iter().enumerate() {
        if r.groups[gi] == Reach::Unreachable {
            continue;
        }
        for (si, reach) in xs.iter().enumerate() {
            if *reach == Reach::Unreachable {
                emit(
                    out,
                    "warning",
                    at(&spots[gi].path, &["slices".into(), si.into()]),
                    "unreachable: a slice before always leaves when it is seen",
                );
            }
        }
    }
    for (gi, xs) in r.events.iter().enumerate() {
        if r.groups[gi] == Reach::Unreachable {
            continue;
        }
        for (i, reach) in xs.iter().enumerate() {
            if *reach == Reach::Unreachable {
                emit(out, "warning", at(&spots[gi].path, &["events".into(), i.into()]), "unreachable: no run of the script gets here (an unconditional divert or jumpTo before it, and nothing leads here)");
            }
        }
    }
    for p in r.never_true {
        let variable = match p.as_slice() {
            [_, Seg::Index(i), rest @ ..] => crate::json::get_at(spots[*i].scene, rest)
                .and_then(|x| x.get("variable"))
                .filter(|x| **x != Json::Null),
            _ => None,
        };
        emit(
            out,
            "warning",
            doc(&p, spots),
            format!(
                "never true: \"{}\" is set nowhere (in no toon), so this test always fails",
                variable.map(|x| js_display(Some(x))).unwrap_or_default()
            ),
        );
    }
    for p in r.loops {
        emit(
            out,
            "warning",
            doc(&p, spots),
            "endless loop: from here the script only goes round (no end, no jump)",
        );
    }
}
fn check_variable_names(out: &mut Vec<Problem>, spots: &[WebtoonSpot], facts: &ToonFacts) {
    fn walk(v: &Json, path: &[Seg], first: &mut Vec<(String, Vec<Seg>)>) {
        fn remember(first: &mut Vec<(String, Vec<Seg>)>, name: Option<&str>, p: Vec<Seg>) {
            if let Some(n) = name.filter(|n| !n.is_empty()) {
                if !first.iter().any(|(x, _)| x == n) {
                    first.push((n.to_string(), p));
                }
            }
        }
        if let Some(xs) = v.as_array() {
            for (i, x) in xs.iter().enumerate() {
                walk(x, &at(path, &[i.into()]), first);
            }
            return;
        }
        let Some(entries) = v.entries() else { return };
        if string(v.get("type")) == Some("setVariable") {
            remember(
                first,
                v.get("params").and_then(|x| string(x.get("variable"))),
                at(path, &["params".into(), "variable".into()]),
            );
        }
        remember(
            first,
            ask_variable(v),
            at(path, &["params".into(), "variable".into()]),
        );
        for key in ["set", "add", "if"] {
            if let Some(o) = v.get(key).filter(|x| x.is_object()) {
                remember(
                    first,
                    string(o.get("variable")),
                    at(path, &[key.into(), "variable".into()]),
                );
            }
        }
        for (key, x) in entries {
            walk(x, &at(path, &[key.as_str().into()]), first);
        }
    }
    let mut first = Vec::new();
    for s in spots {
        walk(s.scene, &s.path, &mut first);
    }
    let mut known = facts.variables.clone();
    known.extend(facts.reads.iter().flatten().cloned());
    known.extend(
        first
            .iter()
            .map(|(n, _)| fact_key(facts.toon.as_deref(), n)),
    );
    for (name, path) in first {
        if let Some(like) = similar_variable(
            &fact_key(facts.toon.as_deref(), &name),
            known.iter().map(String::as_str),
        ) {
            let names = fact_names(facts.toon.as_deref(), [like.as_str()]);
            emit(out, "warning", path, format!("story variable \"{name}\" looks like \"{}\" – the same one? (a slip makes a second variable)", names[0]));
        }
    }
}
fn check_ids(out: &mut Vec<Problem>, spots: &[WebtoonSpot]) {
    let mut dialogs = HashMap::new();
    let mut placements: HashMap<&str, (String, String)> = HashMap::new();
    let mut events = HashMap::new();
    let mut missing = 0;
    // TS emits all dialog errors, then all placement errors, then all event errors.
    for (gi, g) in spots.iter().enumerate() {
        for (si, s) in list(g.scene.get("slices")).iter().enumerate() {
            for (di, d) in list(s.get("dialog")).iter().enumerate() {
                if let Some(id) = string(d.get("id")).filter(|s| !s.is_empty()) {
                    let loc = format!("webtoon scene {}, slice {}", gi + 1, si + 1);
                    if let Some(before) = dialogs.get(id) {
                        emit(out, "error", at(&g.path, &["slices".into(), si.into(), "dialog".into(), di.into(), "id".into()]), format!("text box id \"{id}\" is used twice in this chapter (also {before})"));
                    } else {
                        dialogs.insert(id, loc);
                    }
                }
            }
        }
    }
    for (gi, g) in spots.iter().enumerate() {
        for (si, s) in list(g.scene.get("slices")).iter().enumerate() {
            for (ii, item) in list(s.get("items")).iter().enumerate() {
                if let Some(id) = string(item.get("id")).filter(|s| !s.is_empty()) {
                    let slice = format!("{gi}/{si}");
                    if let Some((before, old_slice)) = placements.get(id) {
                        if *old_slice != slice {
                            emit(out, "error", at(&g.path, &["slices".into(), si.into(), "items".into(), ii.into(), "id".into()]), format!("placement id \"{id}\" is used twice in this chapter (also {before}) – a reader would take both at once"));
                        }
                    } else {
                        placements.insert(
                            id,
                            (format!("webtoon scene {}, slice {}", gi + 1, si + 1), slice),
                        );
                    }
                }
            }
        }
    }
    fn visit<'a>(
        out: &mut Vec<Problem>,
        events: &mut HashMap<&'a str, String>,
        missing: &mut usize,
        xs: &'a [Json],
        path: &[Seg],
        loc: String,
    ) {
        for (i, e) in xs.iter().enumerate() {
            if !e.is_object() {
                continue;
            }
            let Some(id) = string(e.get("id")).filter(|s| !s.is_empty()) else {
                *missing += 1;
                continue;
            };
            if let Some(before) = events.get(id) {
                emit(
                    out,
                    "error",
                    at(path, &[i.into(), "id".into()]),
                    format!("event id \"{id}\" is used twice in this chapter (also {before})"),
                );
            } else {
                events.insert(id, loc.clone());
            }
        }
    }
    for (gi, g) in spots.iter().enumerate() {
        visit(
            out,
            &mut events,
            &mut missing,
            list(g.scene.get("events")),
            &at(&g.path, &["events".into()]),
            format!("webtoon scene {}", gi + 1),
        );
        for (si, s) in list(g.scene.get("slices")).iter().enumerate() {
            let sp = at(&g.path, &["slices".into(), si.into()]);
            visit(
                out,
                &mut events,
                &mut missing,
                list(s.get("events")),
                &at(&sp, &["events".into()]),
                format!("webtoon scene {}, slice {}", gi + 1, si + 1),
            );
            for (ii, it) in list(s.get("items")).iter().enumerate() {
                visit(
                    out,
                    &mut events,
                    &mut missing,
                    list(it.get("events")),
                    &at(&sp, &["items".into(), ii.into(), "events".into()]),
                    format!(
                        "webtoon scene {}, slice {}, item {}",
                        gi + 1,
                        si + 1,
                        ii + 1
                    ),
                );
            }
        }
    }
    if missing > 0 {
        emit(out, "warning", vec![], format!("{missing} event{} no id yet (the reader's save game needs them) – open it in the creator and save: it assigns them", if missing == 1 { " has" } else { "s have" }));
    }
}
