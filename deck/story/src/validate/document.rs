//! File collection and neutral/legacy locale orchestration with inline expression diagnostics.
use crate::expr::analyse::{analyse_text, AnalyseOptions, ExprDiagnostic};
use super::{
    chapter, collage,
    group::{CheckCtx, JumpTargets},
    kanon, map, media, script, season, text_of, truthy, webtoon, Problem as Finding,
};
use crate::{
    json::{Json, Seg},
    neutral::{self, NeutralLanguages},
    neutralize,
    reach::ToonFacts,
};
use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Debug, Serialize)]
pub struct ExprAt {
    pub start: usize,
    pub end: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
pub struct Problem {
    pub level: &'static str,
    pub file: String,
    pub locale: Option<String>,
    pub path: Vec<Value>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expr: Option<ExprAt>,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Validation {
    pub problems: Vec<Problem>,
}
fn path_value(path: &[Seg]) -> Vec<Value> {
    path.iter()
        .map(|s| match s {
            Seg::Key(k) => Value::String(k.clone()),
            Seg::Index(i) => Value::from(*i),
        })
        .collect()
}
struct Collector<'a> {
    file: &'a str,
    locale: Option<&'a str>,
    problems: Vec<Problem>,
}
impl<'a> Collector<'a> {
    fn new(file: &'a str, locale: Option<&'a str>) -> Self {
        Self {
            file,
            locale,
            problems: vec![],
        }
    }
    fn add(&mut self, level: &'static str, path: Vec<Value>, message: impl Into<String>) {
        self.problems.push(Problem {
            level,
            file: self.file.into(),
            locale: self.locale.map(str::to_string),
            path,
            message: message.into(),
            expr: None,
            code: None,
        });
    }
    fn findings(&mut self, findings: Vec<Finding>) {
        for p in findings {
            if let Some(diagnostic) = p.diagnostic {
                self.problems.push(expression_problem(diagnostic, path_value(&p.path), self.file, self.locale, "the condition", None, None));
            } else {
                self.add(p.level, path_value(&p.path), p.message);
            }
        }
    }
}
fn list(v: Option<&Json>) -> &[Json] {
    v.and_then(Json::as_array).unwrap_or(&[])
}
fn string(v: Option<&Json>) -> &str {
    v.and_then(Json::as_str).unwrap_or_default()
}
fn text(v: Option<&Json>) -> String {
    v.map(text_of).unwrap_or_default()
}
fn trimmed(v: Option<&Json>) -> String {
    super::js_trim(&text(v)).to_string()
}
fn nullish(v: Option<&Json>) -> Option<&Json> {
    v.filter(|v| !matches!(v, Json::Null))
}
fn file(ctx: &Json) -> &str {
    string(ctx.get("file"))
}
use crate::script::is_script_kind as script_kind;

/// Owned storage for the typed check context; absent keys remain unknown, not empty-known lists.
#[derive(Default)]
struct Context {
    characters: Vec<String>,
    items: Vec<String>,
    places: Vec<String>,
    toon_places: Vec<String>,
    regions: Vec<String>,
    moods: Vec<String>,
    targets: JumpTargets,
    facts: ToonFacts,
}
impl Context {
    fn new(c: &Json) -> Self {
        let strings = |k| c.get(k).map(Json::strings).unwrap_or_default();
        let mut out = Self {
            characters: strings("characters"),
            items: strings("items"),
            places: strings("places"),
            toon_places: strings("toonPlaces"),
            regions: strings("regions"),
            moods: strings("moods"),
            ..Self::default()
        };
        if let Some(t) = c.get("targets") {
            out.targets.toon = string(t.get("toon")).into();
            out.targets.toons = t.get("toons").map(Json::strings);
            // a null value = the TS callback returning null/undefined = unknown, not a known-empty list
            for (k, v) in t.get("chapters").and_then(Json::entries).unwrap_or(&[]) {
                if matches!(v, Json::Null) {
                    continue;
                }
                out.targets.chapters.insert(
                    k.clone(),
                    list(Some(v)).iter().filter_map(Json::as_f64).collect(),
                );
            }
            for (k, v) in t.get("labels").and_then(Json::entries).unwrap_or(&[]) {
                if matches!(v, Json::Null) {
                    continue;
                }
                out.targets.labels.insert(k.clone(), v.strings());
            }
        }
        if let Some(f) = c.get("facts") {
            out.facts.toon = f.get("toon").and_then(Json::as_str).map(str::to_string);
            out.facts.variables = f.get("variables").map(Json::strings).unwrap_or_default();
            out.facts.labels = f.get("labels").map(Json::strings).unwrap_or_default();
            out.facts.reads = f.get("reads").map(Json::strings);
        }
        out
    }
    fn borrow<'a>(&'a self, c: &'a Json) -> CheckCtx<'a> {
        CheckCtx {
            audio: c.get("audio"),
            characters: c.has("characters").then_some(self.characters.as_slice()),
            cast: c.get("cast"),
            expressions: c.get("expressions"),
            moods: c.has("moods").then_some(self.moods.as_slice()),
            presets: c.get("presets"),
            items: c.has("items").then_some(self.items.as_slice()),
            places: c.has("places").then_some(self.places.as_slice()),
            toon_places: c.has("toonPlaces").then_some(self.toon_places.as_slice()),
            regions: c.has("regions").then_some(self.regions.as_slice()),
            item_variants: c.get("itemVariants"),
            item_respawn: c.get("itemRespawn"),
            facts: c.has("facts").then_some(&self.facts),
            targets: c.has("targets").then_some(&self.targets),
        }
    }
}

pub fn validate_file(kind: &str, data: &Json, locale: &str, ctx: &Json) -> Vec<Problem> {
    let mut c = Collector::new(file(ctx), Some(locale));
    if matches!(data, Json::Null) {
        c.add("error", vec![], format!("no {locale} file"));
        return c.problems;
    }
    let storage = Context::new(ctx);
    let check = storage.borrow(ctx);
    c.findings(match kind {
        "chapter" => chapter::check_chapter(data, locale, &check, ctx.get("seasonStatus")),
        "season" => season::check_season(data, locale, check.items),
        "toon" => season::check_toon(data, locale),
        "index" => season::check_toon_index(data),
        "kanon" => kanon::check_kanon(data, file(ctx)),
        "map" => map::check_world_map(data, Default::default()),
        "colorations" => collage::coloration_problems(data),
        _ if script_kind(kind) => script::check_script(data),
        _ => vec![],
    });
    if !script_kind(kind) && kind != "kanon" {
        c.findings(media::check_media_locale(data));
    }
    c.problems
}

pub fn scene_cast_suggestions(scene: &[String], cast: Option<&Json>, file: &str) -> Vec<Problem> {
    let mut c = Collector::new(file, None);
    if let Some(cast) = cast.filter(|c| truthy(c)) {
        for id in scene {
            if !cast.get(id).is_some_and(truthy) {
                c.add("info", vec![], format!("\"{id}\" appears in the scenes but not in the season's cast – add them to the cast"));
            }
        }
    }
    c.problems
}
fn toon_entry_problems(data: &Json, languages: &NeutralLanguages, ctx: &Json) -> Vec<Problem> {
    let mut problems = validate_file("index", data, languages.source, ctx);
    for p in &mut problems {
        p.locale = None;
    }
    if !neutralize::has_toon_texts(data) {
        return problems;
    }
    let toon = neutral::resolve_toon(data, languages.source, languages);
    let mut c = Collector::new(file(ctx), None);
    for (key, message) in [
        ("title", "title is empty"),
        ("description", "description is empty"),
    ] {
        if trimmed(toon.get(key)).is_empty() {
            c.add("warning", vec![key.into()], message);
        }
    }
    if !toon.get("release").is_some_and(truthy) {
        c.add(
            "warning",
            vec!["release".into()],
            "no release date yet (a date per language)",
        );
    }
    problems.extend(c.problems);
    problems
}
fn leaf_path(path: &[Json]) -> Vec<Value> {
    path.iter()
        .map(|p| serde_json::from_str(&p.to_string()).unwrap())
        .collect()
}
fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}
fn first40(s: &str) -> String {
    String::from_utf16_lossy(&s.encode_utf16().take(40).collect::<Vec<_>>())
}
fn is_text(v: &Json, dialog: bool) -> bool {
    v.as_str().is_some()
        || (dialog
            && v.as_array()
                .is_some_and(|a| a.iter().all(|v| v.as_str().is_some())))
}

pub fn expr_level(p: &ExprDiagnostic) -> &'static str {
    if p.code == "old-clock-syntax" { "error" } else if expr_doubt(&p.code) { "warning" } else { p.severity }
}

/// `exprLevel` for the wasm boundary (validate.ts): doubts warn, the old clock form is an error, else the
/// analyser's own severity
pub fn expr_level_of(code: &str, severity: &str) -> String {
    if code == "old-clock-syntax" { "error" } else if expr_doubt(code) { "warning" } else { severity }.to_string()
}

fn expr_doubt(code: &str) -> bool {
    ["unknown-name", "unknown-variable", "unknown-function", "function-needs-call", "not-a-function", "namespace-needs-member", "argument-count", "argument-type"].contains(&code)
}
fn expression_problem(p: ExprDiagnostic, path: Vec<Value>, file: &str, locale: Option<&str>, what: &str, source: Option<&str>, line: Option<usize>) -> Problem {
    let level = expr_level(&p);
    let at = if p.end > p.start + 1 { format!("{}–{}", p.start + 1, p.end) } else { (p.start + 1).to_string() };
    let expr = ExprAt { start: p.start, end: p.end, line, args: p.args.clone(), suggestion: p.suggestion.clone() };
    let message = if source.is_some() && p.code == "old-clock-syntax" {
        let name = p.args.as_ref().and_then(|a| a.first()).map(String::as_str).unwrap_or("");
        format!("`{{{name}:clock}}` is the old clock form – write `{{clock({name})}}` (stored texts: run the migration 2026-10-06-clock-syntax)")
    } else { p.message };
    let snippet = source.map(|s| {
        let units: Vec<u16> = s.encode_utf16().collect();
        let slice = |a: usize, b: usize| String::from_utf16_lossy(&units[a.min(units.len())..b.min(units.len())]);
        let mut text = slice(p.start, p.end.min(p.start + 40));
        if text.is_empty() { text = slice(p.start.saturating_sub(10), p.start + 10); }
        format!(" `{text}`")
    }).unwrap_or_default();
    Problem { level, file: file.into(), locale: locale.map(str::to_string), path,
        message: format!("{what}: {message} – at {at}{snippet}"), expr: Some(expr), code: Some(format!("expr:{}", p.code)) }
}

pub fn validate_neutral(
    kind: &str,
    data: &Json,
    languages: &NeutralLanguages,
    ctx: &Json,
) -> Validation {
    let mut result = Validation::default();
    let mut c = Collector::new(file(ctx), None);
    if !data.is_object() {
        c.add(
            "error",
            vec![],
            if matches!(data, Json::Null) {
                "no document"
            } else {
                "the document must be an object"
            },
        );
        result.problems = c.problems;
        return result;
    }
    let source = languages.source;
    let mut all = vec![source.to_string()];
    for l in languages.languages {
        if !all.contains(l) {
            all.push(l.clone());
        }
    }
    let resolved = match kind {
        "chapter" => neutral::resolve_chapter(data, source, languages, None),
        "season" => neutral::resolve_season(data, source, languages),
        _ => Json::Null,
    };
    result.problems = if kind == "index" {
        toon_entry_problems(data, languages, ctx)
    } else {
        let mut p = validate_file(kind, &resolved, source, ctx);
        for p in &mut p {
            p.locale = None;
        }
        p
    };
    if kind == "season" {
        c.findings(season::check_published_sequence(
            data,
            ctx.get("publishedSequence"),
        ));
    }
    let storage = Context::new(ctx);
    let known_names = crate::reach::fact_names(storage.facts.toon.as_deref(), storage.facts.variables.iter().map(String::as_str));
    let options = AnalyseOptions { known_names: ctx.has("facts").then_some(known_names.as_slice()), known_items: ctx.has("items").then_some(storage.items.as_slice()), ..Default::default() };
    let mut per_locale = Vec::new();
    for leaf in neutralize::for_each_text(if kind == "index" { "toon" } else { kind }, data) {
        let path = leaf_path(&leaf.path);
        let value = &leaf.value;
        let word = match leaf.leaf.as_str() {
            "dialog" | "message" => "text",
            "choice" => "label",
            other => other,
        };
        let dialog = leaf.leaf == "dialog";
        let expression = matches!(leaf.leaf.as_str(), "dialog" | "message" | "choice");
        if !value.is_object() {
            let dots = path
                .iter()
                .map(|s| {
                    s.as_str()
                        .map(str::to_string)
                        .unwrap_or_else(|| s.to_string())
                })
                .collect::<Vec<_>>()
                .join(".");
            let noun = match leaf.leaf.as_str() {
                "release" => "a date",
                "status" => "a status",
                _ => "a text",
            };
            c.add(
                "error",
                path,
                format!("{dots} must be {noun} per language {{ {source}: … }}"),
            );
            continue;
        }
        for (locale, v) in value.entries().unwrap() {
            let mut l = Collector::new(file(ctx), Some(locale));
            if leaf.leaf == "release" {
                if !super::is_date(v) {
                    l.add(
                        "error",
                        path.clone(),
                        format!("release must be a date YYYY-MM-DD ({locale})"),
                    );
                }
            } else if leaf.leaf == "status" {
                if !v
                    .as_str()
                    .is_some_and(|s| ["published", "draft", "coming-soon"].contains(&s))
                {
                    l.add(
                        "error",
                        path.clone(),
                        format!("status must be published, draft or coming-soon ({locale})"),
                    );
                }
            } else if !is_text(v, dialog) {
                l.add(
                    "error",
                    path.clone(),
                    format!(
                        "the {locale} {word} must be {}",
                        if dialog {
                            "a string or string[]"
                        } else {
                            "a string"
                        }
                    ),
                );
            } else if expression {
                let lines: Vec<&Json> = v
                    .as_array()
                    .map(|a| a.iter().collect())
                    .unwrap_or_else(|| vec![v]);
                for (i, line) in lines.iter().enumerate() {
                    let text = line.as_str().unwrap();
                    if text.contains(['{', '}', '\\']) {
                        let suffix = if v.as_array().is_some() {
                            format!(" (line {})", i + 1)
                        } else {
                            String::new()
                        };
                        for diagnostic in analyse_text(text, &options).errors {
                            l.problems.push(expression_problem(diagnostic, path.clone(), file(ctx), Some(locale), &format!("the {locale} {word}{suffix}"), Some(text), v.as_array().map(|_| i)));
                        }
                    }
                }
            }
            per_locale.extend(l.problems);
        }
        if matches!(leaf.leaf.as_str(), "release" | "status") {
            continue;
        }
        let src = trimmed(value.get(source));
        let quote = |t: &str| {
            if matches!(leaf.leaf.as_str(), "title" | "description") {
                String::new()
            } else {
                format!(" for \"{}\"", first40(t))
            }
        };
        if src.is_empty() {
            if let Some(other) = all
                .iter()
                .find(|l| l.as_str() != source && !trimmed(value.get(l)).is_empty())
            {
                let mut l = Collector::new(file(ctx), Some(source));
                l.add("warning", path.clone(), format!("missing {source} {word}{} (the source language; readers get the {other} text)", quote(&trimmed(value.get(other)))));
                per_locale.extend(l.problems);
            } else if expression {
                c.add(
                    "warning",
                    path.clone(),
                    format!(
                        "empty {word}: no text in any language – the reader shows an empty box"
                    ),
                );
            }
            continue;
        }
        for locale in &all {
            if locale == source {
                continue;
            }
            let tr = trimmed(value.get(locale));
            let mut l = Collector::new(file(ctx), Some(locale));
            if tr.is_empty() {
                l.add(
                    "warning",
                    path.clone(),
                    format!("missing {locale} {word}{}", quote(&src)),
                );
            } else if tr == src {
                l.add(
                    "info",
                    path.clone(),
                    format!("{locale} {word} is the same as {source} (not translated?)"),
                );
            } else if expression && utf16_len(&tr) as f64 > utf16_len(&src) as f64 * 1.3 {
                l.add(
                    "warning",
                    path.clone(),
                    format!(
                        "{locale} {word} is {}% of {source} (> 130%) – check the fit",
                        (utf16_len(&tr) as f64 / utf16_len(&src) as f64 * 100.0).round() as usize
                    ),
                );
            }
            per_locale.extend(l.problems);
        }
    }
    result.problems.extend(c.problems);
    result.problems.extend(per_locale);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_validate_vectors() {
        let cases = Json::parse(include_str!(
            "../../../../server/schema/tables/validate.vectors.json"
        ))
        .unwrap();
        for case in list(cases.get("neutral")) {
            let l = case.get("languages").unwrap();
            let locales = l.get("languages").map(Json::strings).unwrap_or_default();
            let languages = NeutralLanguages {
                source: string(l.get("source")),
                languages: &locales,
            };
            let got = validate_neutral(
                string(case.get("kind")),
                case.get("doc").unwrap(),
                &languages,
                case.get("ctx").unwrap(),
            );
            let actual = serde_json::to_value(got).unwrap();
            let expected = serde_json::from_str::<Value>(&case.get("expect").unwrap().to_string()).unwrap();
            for (i, (a, b)) in actual["problems"].as_array().unwrap().iter().zip(expected["problems"].as_array().unwrap()).enumerate() {
                assert_eq!(a, b, "{:?} problem {i}", case.get("name").unwrap());
            }
            assert_eq!(
                actual,
                expected,
                "{:?}",
                case.get("name").unwrap()
            );
        }
        for section in ["file", "locales", "sceneCast"] {
            for case in list(cases.get(section)) {
                let got = match section {
                    "file" => validate_file(
                        string(case.get("kind")),
                        case.get("doc").unwrap(),
                        string(case.get("locale")),
                        case.get("ctx").unwrap(),
                    ),
                    "locales" => validate_locales(
                        string(case.get("kind")),
                        string(case.get("file")),
                        case.get("files").unwrap(),
                        string(case.get("primary")),
                    ),
                    _ => scene_cast_suggestions(
                        &case.get("scene").unwrap().strings(),
                        case.get("cast"),
                        string(case.get("file")),
                    ),
                };
                assert_eq!(
                    serde_json::to_value(got).unwrap(),
                    serde_json::from_str::<Value>(&case.get("expect").unwrap().to_string())
                        .unwrap(),
                    "{section}: {case:?}"
                );
            }
        }
    }
}

pub fn for_each_slice<'a>(kind: &str, data: &'a Json) -> Vec<(&'a Json, Vec<Seg>)> {
    let groups = if kind == "chapter" {
        webtoon::webtoon_spots(Some(data))
            .into_iter()
            .map(|s| (s.scene, s.path))
            .collect()
    } else {
        vec![(data, vec![])]
    };
    let mut out = vec![];
    for (g, gp) in groups {
        for (i, s) in list(g.get("slices")).iter().enumerate() {
            let mut p = gp.clone();
            p.extend(["slices".into(), i.into()]);
            out.push((s, p));
        }
    }
    out
}

pub fn validate_locales(kind: &str, file: &str, files: &Json, primary: &str) -> Vec<Problem> {
    let Some(source) = files.get(primary).filter(|v| truthy(v)) else {
        return vec![];
    };
    let mut out = vec![];
    for (locale, data) in files.entries().unwrap_or(&[]) {
        if locale == primary || !truthy(data) {
            continue;
        }
        let mut c = Collector::new(file, Some(locale));
        if kind == "season"
            && nullish(source.get("related_items")).unwrap_or(&Json::Array(vec![]))
                != nullish(data.get("related_items")).unwrap_or(&Json::Array(vec![]))
        {
            c.add("warning", vec!["related_items".into()], format!("related_items differ between {primary} and {locale}: they are the same in every language"));
        }
        if kind == "chapter" {
            let a = list(source.get("groups"));
            let b = list(data.get("groups"));
            if a.len() != b.len() {
                c.add(
                    "error",
                    vec!["groups".into()],
                    format!("{locale} has {} groups, {primary} has {}", b.len(), a.len()),
                );
            }
            for (i, g) in a.iter().enumerate() {
                if let Some(other) = b.get(i).filter(|v| truthy(v)) {
                    let sa = list(g.get("slices"));
                    let sb = list(other.get("slices"));
                    if sa.len() != sb.len() {
                        c.add(
                            "error",
                            vec!["groups".into(), i.into(), "slices".into()],
                            format!(
                                "group {}: {locale} has {} slices, {primary} has {}",
                                i + 1,
                                sb.len(),
                                sa.len()
                            ),
                        );
                    }
                }
            }
        } else if kind == "season" || kind == "toon" {
            for key in ["title", "description"] {
                let src = trimmed(source.get(key));
                let tr = trimmed(data.get(key));
                if !src.is_empty() && tr.is_empty() {
                    c.add(
                        "warning",
                        vec![key.into()],
                        format!("missing {locale} {key}"),
                    );
                } else if !src.is_empty() && tr == src {
                    c.add(
                        "info",
                        vec![key.into()],
                        format!("{locale} {key} is the same as {primary} (not translated?)"),
                    );
                }
            }
            if kind == "season" {
                if source.get("cover").unwrap_or(&Json::Null)
                    != data.get("cover").unwrap_or(&Json::Null)
                {
                    c.add("warning",vec!["cover".into()],format!("the cover differs between {primary} and {locale}: covers are the same in every language (the title is rendered by the UI, cover.lettering)"));
                }
                let numbers = |doc: &Json| {
                    let mut ns: Vec<f64> = list(doc.get("sequence"))
                        .iter()
                        .map(|v| v.get("number").map(super::to_number).unwrap_or(f64::NAN))
                        .collect();
                    ns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                    ns.iter()
                        .map(|n| n.to_string())
                        .collect::<Vec<_>>()
                        .join(",")
                };
                let a = numbers(source);
                let b = numbers(data);
                if a != b {
                    c.add(
                        "warning",
                        vec!["sequence".into()],
                        format!(
                            "{locale} season lists chapters {}, {primary} lists {}",
                            if b.is_empty() { "–" } else { &b },
                            if a.is_empty() { "–" } else { &a }
                        ),
                    );
                }
            }
        } else if script_kind(kind) || kind == "kanon" {
            if !trimmed(source.get("text")).is_empty()
                && trimmed(data.get("text")).is_empty()
            {
                c.add(
                    "info",
                    vec!["text".into()],
                    format!(
                        "the {locale} {} is empty",
                        if kind == "kanon" { "text" } else { "script" }
                    ),
                );
            }
            out.extend(c.problems);
            continue;
        }
        for (slice, path) in for_each_slice(kind, source) {
            let Some(other) = crate::json::get_at(data, &path).filter(|v| truthy(v)) else {
                continue;
            };
            let mut at = path_value(&path);
            if slice.get("image") != other.get("image") {
                let mut p = at.clone();
                p.push("image".into());
                c.add("info", p, format!("{locale} uses another image (override)"));
            }
            if (slice.get("sensitive") == Some(&Json::Bool(true)))
                != (other.get("sensitive") == Some(&Json::Bool(true)))
            {
                let mut p = at.clone();
                p.push("sensitive".into());
                c.add("warning",p,format!("\"sensitive\" differs between {primary} and {locale}: it is the same in every language"));
            }
            let da = list(slice.get("dialog"));
            let db = list(other.get("dialog"));
            at.push("dialog".into());
            if da.len() != db.len() {
                c.add(
                    "error",
                    at,
                    format!(
                        "{locale} has {} text boxes, {primary} has {}",
                        db.len(),
                        da.len()
                    ),
                );
                continue;
            }
            for (i, d) in da.iter().enumerate() {
                let o = &db[i];
                let mut dp = at.clone();
                dp.push(i.into());
                if d.get("id").unwrap_or(&Json::Null) != o.get("id").unwrap_or(&Json::Null) {
                    let mut p = dp.clone();
                    p.push("id".into());
                    c.add(
                        "error",
                        p,
                        format!(
                            "text box {}: id {} ≠ {} (order differs)",
                            i + 1,
                            super::js_display(o.get("id")),
                            super::js_display(d.get("id"))
                        ),
                    );
                }
                dp.push("text".into());
                let src = trimmed(d.get("text"));
                let tr = trimmed(o.get("text"));
                if !src.is_empty() && tr.is_empty() {
                    c.add(
                        "warning",
                        dp,
                        format!("missing {locale} text for \"{}\"", first40(&src)),
                    );
                } else if !src.is_empty() && tr == src {
                    c.add(
                        "info",
                        dp,
                        format!("{locale} text is the same as {primary} (not translated?)"),
                    );
                } else if !src.is_empty() && utf16_len(&tr) as f64 > utf16_len(&src) as f64 * 1.3 {
                    c.add(
                        "warning",
                        dp,
                        format!(
                            "{locale} text is {}% of {primary} (> 130%) – check the fit",
                            (utf16_len(&tr) as f64 / utf16_len(&src) as f64 * 100.0).round()
                                as usize
                        ),
                    );
                }
            }
        }
        out.extend(c.problems);
    }
    out
}
