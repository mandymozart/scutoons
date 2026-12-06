//! Language-neutral documents (agents/NEUTRAL.md): one stored document per chapter and season (`chapter:<toon>:<n>`,
//! `season:<toon>:<n>` – no locale segment). Structure exists once; every text leaf is a locale map `{ de: …, en: … }`,
//! and so are the per-language non-texts (`release`, season `sequence[].status`). No `language`, no chapter `status`.
//!
//! Ported from @scutoons/content `neutral.ts` – the reader's shape does not change: `resolve*` turns a neutral
//! document + the served locale into the per-locale `Chapter` / `Group` / `Season`. The library (server
//! `Domain\Content\NeutralDoc`) does the same in PHP; all three are tested against the golden fixtures in
//! shared/content/test/fixtures/neutral/ so they produce identical answers.
use crate::json::{self, Json};
use crate::script;

/// the texts (locale maps) of an event's params, by event type (neutral.ts EVENT_TEXT_FIELDS)
pub const EVENT_TEXT_FIELDS: [(&str, &[&str]); 3] = [
    ("showMessage", &["text"]),
    ("addChoice", &["label"]),
    ("askText", &["text", "placeholder", "answer", "default"]),
];

/// The toon's languages as `NeutralLanguages` in TS: the source and the ordered list
pub struct NeutralLanguages<'a> {
    pub source: &'a str,
    pub languages: &'a [String],
}

fn is_blank(text: &str) -> bool {
    // JS trim(): every Unicode whitespace and the BOM; the server's NeutralDoc matches it
    text.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}').is_empty()
}

/// Whether a locale map's value is a text (not blank; a list counts when one of its lines isn't blank)
pub fn is_locale_value(value: &Json) -> bool {
    match value {
        Json::String(text) => !is_blank(text),
        Json::Array(lines) => lines.iter().any(|line| matches!(line, Json::String(text) if !is_blank(text))),
        _ => false,
    }
}

/// The locales to try for a text: the served one, the source, the toon's other languages (no duplicates)
pub fn locale_chain(locale: &str, languages: &NeutralLanguages) -> Vec<String> {
    script::locale_chain(Some(locale), languages.source, languages.languages)
}

/**
 * A locale map's value: the first locale of the chain that has one, else the first value there is; none when there
 * is none. Anything that is not a locale map (an older plain string) is returned as it is. A stored `null` counts
 * as no value, like the TS `??` / `=== null` callers treat it.
 */
pub fn resolve_text<'a>(value: &'a Json, chain: &[String]) -> Option<&'a Json> {
    if !value.is_object() {
        return match value {
            Json::Null => None,
            other => Some(other),
        };
    }
    let entries = value.entries()?;
    for locale in chain {
        if let Some(text) = entries.iter().find(|(k, _)| k == locale).map(|(_, v)| v) {
            if is_locale_value(text) {
                return Some(text);
            }
        }
    }
    entries.iter().map(|(_, v)| v).find(|text| is_locale_value(text))
}

fn add_locales(value: &Json, out: &mut Vec<String>) {
    let Some(entries) = value.entries() else { return };
    for (locale, text) in entries {
        if is_locale_value(text) && !out.contains(locale) {
            out.push(locale.clone());
        }
    }
}

/// The locales a neutral document has, in its own order: the locales of its `title`. [] = it has no title at all
/// (then it serves every locale).
pub fn neutral_locales(doc: &Json) -> Vec<String> {
    let mut out = Vec::new();
    if !doc.is_object() {
        return out;
    }
    if let Some(title) = doc.get("title") {
        add_locales(title, &mut out);
    }
    out
}

/// The locale a neutral document is served in for an asked locale (see neutral.ts's header) + whether that is a
/// fallback
pub fn served_locale(doc: &Json, locale: &str, languages: &NeutralLanguages) -> (String, bool) {
    let has = neutral_locales(doc);
    if has.is_empty() {
        return (locale.to_string(), false);
    }
    let served = locale_chain(locale, languages).into_iter().find(|l| has.contains(l)).unwrap_or_else(|| has[0].clone());
    let fallback = served != locale;
    (served, fallback)
}

fn text_field(target: &mut Vec<(String, Json)>, key: &str, chain: &[String]) {
    if target.iter().any(|(k, _)| k == key) {
        let resolved = target.iter().find(|(k, _)| k == key).and_then(|(_, v)| resolve_text(v, chain).cloned());
        json::set(target, key, resolved.unwrap_or(Json::String(String::new())));
    }
}

fn resolve_event(event: &Json, chain: &[String]) -> Json {
    let (Some(entries), Some(params)) = (event.entries(), event.get("params").and_then(Json::entries)) else {
        return event.clone();
    };
    let fields: &[&str] = EVENT_TEXT_FIELDS
        .iter()
        .find(|(kind, _)| event.get("type").and_then(Json::as_str) == Some(*kind))
        .map(|(_, fields)| *fields)
        .unwrap_or(&[]);
    let fields: Vec<&str> = fields.iter().copied().filter(|f| params.iter().any(|(k, _)| k == f)).collect();
    if fields.is_empty() {
        return event.clone();
    }
    let mut params = params.to_vec();
    for field in fields {
        text_field(&mut params, field, chain);
    }
    let mut out = entries.to_vec();
    json::set(&mut out, "params", Json::Object(params));
    Json::Object(out)
}

fn resolve_events(events: &Json, chain: &[String]) -> Json {
    match events.as_array() {
        Some(list) => Json::Array(list.iter().map(|e| resolve_event(e, chain)).collect()),
        None => events.clone(),
    }
}

fn resolve_slice_with(slice: &Json, chain: &[String]) -> Json {
    let Some(entries) = slice.entries() else { return slice.clone() };
    let mut out = entries.to_vec();
    if let Some(dialog) = slice.get("dialog").and_then(Json::as_array) {
        let resolved: Vec<Json> = dialog
            .iter()
            .map(|d| {
                let Some(entries) = d.entries() else { return d.clone() };
                let mut copy = entries.to_vec();
                text_field(&mut copy, "text", chain);
                Json::Object(copy)
            })
            .collect();
        json::set(&mut out, "dialog", Json::Array(resolved));
    }
    if slice.has("events") {
        json::set(&mut out, "events", resolve_events(slice.get("events").unwrap(), chain));
    }
    if let Some(items) = slice.get("items").and_then(Json::as_array) {
        let resolved: Vec<Json> = items
            .iter()
            .map(|item| {
                if item.is_object() && item.has("events") {
                    let mut copy = item.entries().unwrap().to_vec();
                    json::set(&mut copy, "events", resolve_events(item.get("events").unwrap(), chain));
                    Json::Object(copy)
                } else {
                    item.clone()
                }
            })
            .collect();
        json::set(&mut out, "items", Json::Array(resolved));
    }
    Json::Object(out)
}

fn resolve_group_with(group: &Json, chain: &[String]) -> Json {
    let Some(entries) = group.entries() else { return group.clone() };
    let mut out = entries.to_vec();
    if let Some(slices) = group.get("slices").and_then(Json::as_array) {
        json::set(&mut out, "slices", Json::Array(slices.iter().map(|s| resolve_slice_with(s, chain)).collect()));
    }
    if group.has("events") {
        json::set(&mut out, "events", resolve_events(group.get("events").unwrap(), chain));
    }
    Json::Object(out)
}

/// A neutral slice in a locale (its text boxes' and events' texts resolved; the creator's canvas and previews)
pub fn resolve_slice(slice: &Json, locale: &str, languages: &NeutralLanguages) -> Json {
    resolve_slice_with(slice, &locale_chain(locale, languages))
}

/**
 * A text leaf as one line for a list / preview (a locale map's text in the chain – else the first there is –, a plain
 * string, or a string[] joined by spaces); "" when there is none
 */
pub fn preview_text(value: &Json, chain: &[String]) -> String {
    match resolve_text(value, chain) {
        Some(Json::Array(lines)) => lines.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(" "),
        Some(Json::String(text)) => text.clone(),
        _ => String::new(),
    }
}

/// A neutral group in the served locale (the reader's `Group`)
pub fn resolve_group(doc: &Json, locale: &str, languages: &NeutralLanguages) -> Json {
    resolve_group_with(doc, &locale_chain(locale, languages))
}

/**
 * A neutral chapter in the served locale (the reader's `Chapter`): texts and `release` resolved, `language` = the
 * locale, `status` = the season's status of the chapter in that locale when given (the deprecated mirror older
 * viewer builds read).
 */
pub fn resolve_chapter(doc: &Json, locale: &str, languages: &NeutralLanguages, status: Option<&str>) -> Json {
    let chain = locale_chain(locale, languages);
    let mut out = doc.entries().map(|e| e.to_vec()).unwrap_or_default();
    for key in ["title", "description", "release"] {
        text_field(&mut out, key, &chain);
    }
    json::set(&mut out, "language", Json::String(locale.to_string()));
    if let Some(status) = status.filter(|s| !s.is_empty()) {
        json::set(&mut out, "status", Json::String(status.to_string()));
    }
    if let Some(scenes) = doc.get("scenes").and_then(Json::as_array) {
        let resolved: Vec<Json> = scenes
            .iter()
            .map(|scene| {
                let Some(entries) = scene.entries() else { return scene.clone() };
                let mut copy = entries.to_vec();
                text_field(&mut copy, "title", &chain);
                if let Some(representations) = scene.get("representations").and_then(Json::as_array) {
                    let resolved: Vec<Json> = representations
                        .iter()
                        .map(|r| {
                            if r.is_object() && r.get("kind").and_then(Json::as_str) == Some("webtoon") {
                                resolve_group_with(r, &chain)
                            } else {
                                r.clone()
                            }
                        })
                        .collect();
                    json::set(&mut copy, "representations", Json::Array(resolved));
                }
                Json::Object(copy)
            })
            .collect();
        json::set(&mut out, "scenes", Json::Array(resolved));
    }
    Json::Object(out)
}

/// A neutral season in the served locale (the reader's `Season`): texts, `release`, `sequence[].status` resolved,
/// `language` = the locale
pub fn resolve_season(doc: &Json, locale: &str, languages: &NeutralLanguages) -> Json {
    let chain = locale_chain(locale, languages);
    let mut out = doc.entries().map(|e| e.to_vec()).unwrap_or_default();
    for key in ["title", "description", "release"] {
        text_field(&mut out, key, &chain);
    }
    json::set(&mut out, "language", Json::String(locale.to_string()));
    if let Some(sequence) = doc.get("sequence").and_then(Json::as_array) {
        let resolved: Vec<Json> = sequence
            .iter()
            .map(|item| {
                if !item.is_object() || !item.has("status") {
                    return item.clone();
                }
                let mut copy = item.entries().unwrap().to_vec();
                match resolve_text(item.get("status").unwrap(), &chain) {
                    Some(status) if !matches!(status, Json::Null) => json::set(&mut copy, "status", status.clone()),
                    _ => copy.retain(|(k, _)| k != "status"),
                }
                Json::Object(copy)
            })
            .collect();
        json::set(&mut out, "sequence", Json::Array(resolved));
    }
    Json::Object(out)
}

/**
 * The toon entry's per-language settings in a locale (the reader's `ToonSettings`): `id` (the entry's), `title`,
 * `language` = the locale, `release` and `description` when the entry has them, `status` = the language's
 * `languageStatus` (missing → the source's → …; none at all → no status = published). The entry's language-neutral
 * settings are merged by the library as before.
 */
pub fn resolve_toon(entry: &Json, locale: &str, languages: &NeutralLanguages) -> Json {
    let chain = locale_chain(locale, languages);
    let mut out: Vec<(String, Json)> = Vec::new();
    if let Some(id) = entry.get("id") {
        out.push(("id".to_string(), id.clone()));
    }
    out.push(("title".to_string(), resolve_text(entry.get("title").unwrap_or(&Json::Null), &chain).cloned().unwrap_or(Json::String(String::new()))));
    out.push(("language".to_string(), Json::String(locale.to_string())));
    if entry.has("release") {
        out.push(("release".to_string(), resolve_text(entry.get("release").unwrap(), &chain).cloned().unwrap_or(Json::String(String::new()))));
    }
    if let Some(status) = entry.get("languageStatus").and_then(|s| resolve_text(s, &chain)) {
        if !matches!(status, Json::Null) {
            out.push(("status".to_string(), status.clone()));
        }
    }
    if entry.has("description") {
        out.push(("description".to_string(), resolve_text(entry.get("description").unwrap(), &chain).cloned().unwrap_or(Json::String(String::new()))));
    }
    Json::Object(out)
}

/**
 * The toon's name in a locale (owner decision 4: the name is the entry's `title`): `title` resolved locale → source →
 * the toon's other languages → any; an older entry without one: its deprecated `i18n.<l>.name` the same way; else the
 * id. Every list / menu / nav reads the name through this.
 */
pub fn toon_name(entry: Option<&Json>, locale: &str) -> String {
    let Some(entry) = entry.filter(|e| e.is_object()) else { return String::new() };
    let keys = |value: Option<&Json>| -> Vec<String> { value.and_then(Json::entries).map(|e| e.iter().map(|(k, _)| k.clone()).collect()).unwrap_or_default() };
    let (source, languages) = script::toon_languages(
        entry.get("sourceLanguage").and_then(Json::as_str),
        &entry.get("languages").map(Json::strings).unwrap_or_default(),
        &keys(entry.get("title")),
        &keys(entry.get("i18n")),
    );
    let chain = locale_chain(locale, &NeutralLanguages { source: &source, languages: &languages });
    if let Some(Json::String(title)) = entry.get("title").and_then(|t| resolve_text(t, &chain)) {
        if !is_blank(title) {
            return title.clone();
        }
    }
    // the deprecated `i18n.<l>.name`, the same chain
    let names: Vec<(String, Json)> = entry
        .get("i18n")
        .and_then(Json::entries)
        .map(|i18n| {
            i18n.iter()
                .filter_map(|(locale, value)| value.entries().and_then(|v| v.iter().find(|(k, _)| k == "name")).map(|(_, name)| (locale.clone(), name.clone())))
                .collect()
        })
        .unwrap_or_default();
    if let Some(Json::String(legacy)) = resolve_text(&Json::Object(names), &chain) {
        if !is_blank(legacy) {
            return legacy.clone();
        }
    }
    entry.get("id").and_then(Json::as_str).unwrap_or("").to_string()
}

/**
 * A neutral document for an asked locale, as the library serves it: the served locale (+ fallback flag) and the
 * document in it (a chapter's `status` = `chapterStatus` when given, else none; a toon entry → its `ToonSettings`)
 */
pub fn resolve_neutral(kind: &str, doc: &Json, locale: &str, languages: &NeutralLanguages, chapter_status: Option<&str>) -> Json {
    let (served, fallback) = served_locale(doc, locale, languages);
    let resolved = match kind {
        "chapter" => resolve_chapter(doc, &served, languages, chapter_status),
        "season" => resolve_season(doc, &served, languages),
        _ => resolve_toon(doc, &served, languages),
    };
    Json::Object(vec![("locale".to_string(), Json::String(served)), ("fallback".to_string(), Json::Bool(fallback)), ("doc".to_string(), resolved)])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::deep_equal;

    // the fixture files every implementation reads (shared/content/test/fixtures/neutral/ – TS + PHP read the same)
    const FIXTURES: [(&str, &str); 6] = [
        ("chapter.json", include_str!("../../../shared/content/test/fixtures/neutral/chapter.json")),
        ("chapter-partial.json", include_str!("../../../shared/content/test/fixtures/neutral/chapter-partial.json")),
        ("chapter-other-locale.json", include_str!("../../../shared/content/test/fixtures/neutral/chapter-other-locale.json")),
        ("season.json", include_str!("../../../shared/content/test/fixtures/neutral/season.json")),
        ("toon.json", include_str!("../../../shared/content/test/fixtures/neutral/toon.json")),
        ("toon-partial.json", include_str!("../../../shared/content/test/fixtures/neutral/toon-partial.json")),
    ];

    fn languages_of<'a>(fixture: &'a Json, list: &'a mut Vec<String>) -> NeutralLanguages<'a> {
        *list = fixture.get("languages").unwrap().get("languages").map(Json::strings).unwrap_or_default();
        NeutralLanguages { source: fixture.get("languages").unwrap().get("source").unwrap().as_str().unwrap(), languages: list }
    }

    #[test]
    fn the_golden_fixtures_served_locale_fallback_and_resolved_document() {
        for (name, text) in FIXTURES {
            let fixture = Json::parse(text).unwrap();
            let doc = fixture.get("doc").unwrap();
            let kind = fixture.get("kind").unwrap().as_str().unwrap();
            let mut list = Vec::new();
            let languages = languages_of(&fixture, &mut list);
            let status = fixture.get("status").and_then(Json::as_str);
            for case in fixture.get("cases").unwrap().as_array().unwrap() {
                let locale = case.get("locale").unwrap().as_str().unwrap();
                let got = resolve_neutral(kind, doc, locale, &languages, status);
                assert!(deep_equal(&got, case.get("expected").unwrap()), "{name} {locale}: {got:?}");
            }
        }
    }

    #[test]
    fn resolution_never_changes_the_stored_document() {
        let fixture = Json::parse(FIXTURES[0].1).unwrap();
        let doc = fixture.get("doc").unwrap();
        let before = doc.to_string();
        let mut list = Vec::new();
        let languages = languages_of(&fixture, &mut list);
        resolve_neutral("chapter", doc, "en", &languages, Some("published"));
        assert_eq!(doc.to_string(), before);
    }

    /// the cases every language runs (server/schema/tables/neutral.vectors.json)
    #[test]
    fn the_neutral_vectors() {
        let file = Json::parse(include_str!("../../../server/schema/tables/neutral.vectors.json")).unwrap();
        for case in file.get("isLocaleValue").unwrap().as_array().unwrap() {
            assert_eq!(is_locale_value(case.get("value").unwrap()), case.get("expect").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("resolveText").unwrap().as_array().unwrap() {
            let chain = case.get("chain").unwrap().strings();
            let got = resolve_text(case.get("value").unwrap(), &chain).cloned().unwrap_or(Json::Null);
            assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}");
        }
        for case in file.get("previewText").unwrap().as_array().unwrap() {
            let chain = case.get("chain").unwrap().strings();
            assert_eq!(preview_text(case.get("value").unwrap(), &chain), case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
        for case in file.get("neutralLocales").unwrap().as_array().unwrap() {
            let expect: Vec<String> = case.get("expect").unwrap().strings();
            assert_eq!(neutral_locales(case.get("doc").unwrap()), expect, "{case:?}");
        }
        for case in file.get("servedLocale").unwrap().as_array().unwrap() {
            let languages = case.get("languages").unwrap();
            let source = languages.get("source").unwrap().as_str().unwrap();
            let list = languages.get("languages").map(Json::strings).unwrap_or_default();
            let languages = NeutralLanguages { source, languages: &list };
            let got = served_locale(case.get("doc").unwrap(), case.get("locale").unwrap().as_str().unwrap(), &languages);
            let expect = case.get("expect").unwrap();
            assert_eq!(got.0, expect.get("locale").unwrap().as_str().unwrap(), "{case:?}");
            assert_eq!(got.1, expect.get("fallback").unwrap() == &Json::Bool(true), "{case:?}");
        }
        for case in file.get("resolveSlice").unwrap().as_array().unwrap() {
            let languages = case.get("languages").unwrap();
            let source = languages.get("source").unwrap().as_str().unwrap();
            let list = languages.get("languages").map(Json::strings).unwrap_or_default();
            let got = resolve_slice(case.get("doc").unwrap(), case.get("locale").unwrap().as_str().unwrap(), &NeutralLanguages { source, languages: &list });
            assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}");
        }
        for case in file.get("resolveGroup").unwrap().as_array().unwrap() {
            let languages = case.get("languages").unwrap();
            let source = languages.get("source").unwrap().as_str().unwrap();
            let list = languages.get("languages").map(Json::strings).unwrap_or_default();
            let got = resolve_group(case.get("doc").unwrap(), case.get("locale").unwrap().as_str().unwrap(), &NeutralLanguages { source, languages: &list });
            assert!(deep_equal(&got, case.get("expect").unwrap()), "{case:?}");
        }
        for case in file.get("toonName").unwrap().as_array().unwrap() {
            let entry = case.get("entry").unwrap();
            let got = toon_name(if matches!(entry, Json::Null) { None } else { Some(entry) }, case.get("locale").unwrap().as_str().unwrap());
            assert_eq!(got, case.get("expect").unwrap().as_str().unwrap(), "{case:?}");
        }
    }
}
