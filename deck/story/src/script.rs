pub use crate::languages::{is_language, DEFAULT_SOURCE_LANGUAGE, LANGUAGES};

/// The entity kinds holding a screenplay (`ToonScript`), in the shared list's order
pub const SCRIPT_KINDS: [&str; 2] = ["season-script", "chapter-script"];

/// whether `kind` is a script entity (`season-script` / `chapter-script` – a key with more parts is no kind)
pub fn is_script_kind(kind: &str) -> bool {
    SCRIPT_KINDS.contains(&kind)
}

/// the fields a screenplay's `meta` may carry (script.ts SCRIPT_META_FIELDS)
pub const SCRIPT_META_FIELDS: [&str; 6] = ["title", "author", "status", "date", "basedOn", "basedOnFrom"];

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ScriptOutlineItem {
    pub kind: OutlineKind,
    pub line: usize,
    pub number: u32,
    pub heading: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OutlineKind {
    Chapter,
    Scene,
    Song,
}

pub fn locale_chain(served: Option<&str>, source: &str, languages: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for locale in served.into_iter().chain([source]).chain(languages.iter().map(String::as_str)) {
        if !out.iter().any(|seen| seen == locale) {
            out.push(locale.to_string());
        }
    }
    out
}

pub fn toon_languages(
    source_language: Option<&str>,
    languages: &[String],
    title_locales: &[String],
    i18n_locales: &[String],
) -> (String, Vec<String>) {
    let listed: Vec<&str> = languages.iter().map(String::as_str).filter(|l| is_language(l)).collect();
    let titled = if listed.is_empty() {
        title_locales.iter().map(String::as_str).filter(|l| is_language(l)).collect::<Vec<_>>()
    } else {
        listed
    };
    let available = if titled.is_empty() {
        i18n_locales.iter().map(String::as_str).filter(|l| is_language(l)).collect::<Vec<_>>()
    } else {
        titled
    };
    let source = match source_language {
        Some(source) if is_language(source) => source.to_string(),
        _ => available.first().map_or(DEFAULT_SOURCE_LANGUAGE, |l| *l).to_string(),
    };
    let mut out = vec![source.clone()];
    for language in available.iter().filter(|l| **l != source) {
        if !out.iter().any(|seen| seen == language) {
            out.push(language.to_string());
        }
    }
    (source, out)
}

enum Marker {
    Chapter(u32),
    Song(u32),
}

fn marker(line: &str) -> Option<Marker> {
    let s = line.trim_start().strip_prefix('#')?.trim_start();
    let digits: usize = s.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let number: u32 = s[..digits].parse().ok()?;
    let word = s[digits..].strip_prefix('.')?.trim();
    if word.eq_ignore_ascii_case("kapitel") || word.eq_ignore_ascii_case("chapter") {
        Some(Marker::Chapter(number))
    } else if word.eq_ignore_ascii_case("lied") || word.eq_ignore_ascii_case("song") {
        Some(Marker::Song(number))
    } else {
        None
    }
}

fn title_line(line: &str) -> Option<&str> {
    let s = line.trim_start().strip_prefix('#')?;
    let first = s.as_bytes().first()?;
    if !first.is_ascii_whitespace() {
        return None;
    }
    Some(s.trim())
}

fn scene_line(line: &str) -> Option<(u32, &str)> {
    let digits: usize = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let rest = line[digits..].trim_start();
    if rest.len() == line[digits..].len() || rest.is_empty() {
        return None;
    }
    Some((line[..digits].parse().ok()?, rest.trim_end()))
}

fn page_break(line: &str) -> bool {
    line.starts_with("---")
}

fn titles_after(lines: &[&str], at: usize) -> Vec<String> {
    let mut titles = Vec::new();
    let mut j = at + 1;
    while j < lines.len() && j <= at + 4 && titles.len() < 2 {
        if !lines[j].trim().is_empty() {
            if marker(lines[j]).is_some() {
                break;
            }
            match title_line(lines[j]) {
                Some(title) => titles.push(title.to_string()),
                None => break,
            }
        }
        j += 1;
    }
    titles
}

pub fn script_outline(text: &str, chapter: bool) -> Vec<ScriptOutlineItem> {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = Vec::new();
    let mut in_chapter = chapter;
    let mut in_song = false;
    for (i, line) in lines.iter().enumerate() {
        let mark = marker(line);
        if let Some(mark) = mark {
            let (kind, number) = match mark {
                Marker::Chapter(n) => (OutlineKind::Chapter, n),
                Marker::Song(n) => (OutlineKind::Song, n),
            };
            let titles = titles_after(&lines, i);
            out.push(ScriptOutlineItem {
                kind,
                line: i + 1,
                number,
                heading: String::new(),
                title: titles.first().cloned(),
                subtitle: (kind == OutlineKind::Chapter).then(|| titles.get(1).cloned()).flatten(),
            });
            in_chapter = kind == OutlineKind::Chapter;
            in_song = kind == OutlineKind::Song;
            continue;
        }
        if in_song {
            if page_break(line) {
                in_song = false;
            }
            continue;
        }
        if in_chapter {
            if let Some((number, heading)) = scene_line(line) {
                out.push(ScriptOutlineItem {
                    kind: OutlineKind::Scene,
                    line: i + 1,
                    number,
                    heading: heading.to_string(),
                    title: None,
                    subtitle: None,
                });
            }
        }
    }
    out
}

pub fn scene_text<'a>(text: &'a str, outline: &[ScriptOutlineItem], number: u32) -> Option<&'a str> {
    let at = outline.iter().position(|item| item.kind == OutlineKind::Scene && item.number == number)?;
    let end = outline.get(at + 1).map_or(text.len(), |next| byte_at_line(text, next.line - 1));
    text.get(byte_at_line(text, outline[at].line - 1)..end)
}

fn byte_at_line(text: &str, line: usize) -> usize {
    text.match_indices('\n').nth(line.saturating_sub(1)).map_or(text.len(), |(i, _)| i + 1)
}

pub fn script_keys(reference: &str, locales: &[String]) -> Vec<String> {
    locales.iter().map(|locale| format!("{reference}:{locale}")).collect()
}

/// Where a chapter's screenplay is, in the order to try (research/KANON.md §3): its own chapter script, else the
/// script of the season it belongs to (scene numbers run through a season's script).
pub fn chapter_script_entities(toon: &str, chapter: u32, season: Option<u32>) -> Vec<String> {
    let mut out = vec![format!("chapter-script:{toon}:{chapter}")];
    if let Some(season) = season.filter(|s| *s != 0) {
        out.push(format!("season-script:{toon}:{season}"));
    }
    out
}

/// The stored `languages` list for `source`: the source first, then the rest without repeats or the source itself.
/// Codes are kept as written – stored locales are not the content-language list, nothing is validated or sorted.
pub fn with_toon_languages(source: &str, languages: &[String]) -> Vec<String> {
    let mut out = vec![source.to_string()];
    for language in languages {
        if *language != source && !out.contains(language) {
            out.push(language.clone());
        }
    }
    out
}

/// The index-entry write (@scutoons/content `withToonLanguages`): a copy of `entry` carrying `sourceLanguage` plus
/// the ordered `languages` list (`with_toon_languages`); every other field of the entry is kept. A non-object entry
/// writes onto an empty one, like the TS spread.
pub fn with_toon_languages_entry(entry: &crate::json::Json, source: &str, languages: &[String]) -> crate::json::Json {
    use crate::json::{set, Json};
    let mut out = entry.entries().map(|e| e.to_vec()).unwrap_or_default();
    set(&mut out, "sourceLanguage", Json::String(source.to_string()));
    set(&mut out, "languages", Json::Array(with_toon_languages(source, languages).into_iter().map(Json::String).collect()));
    Json::Object(out)
}

pub fn parse_season_script(reference: &str) -> Option<(&str, u32)> {
    let (toon, season) = reference.strip_prefix("season-script:")?.split_once(':')?;
    if toon.is_empty() || toon.contains(':') || season.contains(':') {
        return None;
    }
    Some((toon, season.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "\
# 3. Kapitel
# Die Stadt
# der toten Fische

24  INT. KÜCHE - NACHT
Alma kocht.

25  EXT. ALTERLAA KIRCHENVORPLATZ
Vorplatz.
Leere.

# 0. Lied
# Winter
Singt.

---
# 4. Kapitel
1  INT. TITEL - TAG
Neue Szene.
";

    #[test]
    fn the_outline_counts_scenes_inside_a_chapter_only() {
        let outline = script_outline(SCRIPT, false);
        let kinds: Vec<_> = outline.iter().map(|i| (i.kind, i.number)).collect();
        assert_eq!(
            kinds,
            [
                (OutlineKind::Chapter, 3),
                (OutlineKind::Scene, 24),
                (OutlineKind::Scene, 25),
                (OutlineKind::Song, 0),
                (OutlineKind::Chapter, 4),
                (OutlineKind::Scene, 1),
            ]
        );
        let third = &outline[0];
        assert_eq!((third.line, third.title.as_deref(), third.subtitle.as_deref()), (1, Some("Die Stadt"), Some("der toten Fische")));
        let song = &outline[3];
        assert_eq!((song.line, song.title.as_deref()), (12, Some("Winter")));
        let scene = &outline[2];
        assert_eq!((scene.line, scene.heading.as_str()), (8, "EXT. ALTERLAA KIRCHENVORPLATZ"));
        assert!(outline.iter().all(|i| i.number != 26));
    }

    #[test]
    fn a_chapter_script_counts_scenes_without_markers() {
        let outline = script_outline("1  INT. EINS - TAG\nText.\n2  EXT. ZWEI\n", true);
        assert_eq!(outline.iter().map(|i| i.number).collect::<Vec<_>>(), [1, 2]);
        assert!(script_outline("1  INT. EINS - TAG\n", false).is_empty(), "outside a chapter a numbered line is no scene");
    }

    #[test]
    fn a_scene_text_runs_to_the_next_outline_row() {
        let outline = script_outline(SCRIPT, false);
        let text = scene_text(SCRIPT, &outline, 25).unwrap();
        assert_eq!(text, "25  EXT. ALTERLAA KIRCHENVORPLATZ\nVorplatz.\nLeere.\n\n");
        assert!(scene_text(SCRIPT, &outline, 26).is_none(), "a missing scene gives nothing, never a made-up block");
    }

    #[test]
    fn toon_languages_keep_the_source_first_and_fall_back() {
        let (source, languages) = toon_languages(Some("en"), &["de".into(), "en".into()], &[], &[]);
        assert_eq!((source.as_str(), languages), ("en", vec!["en".to_string(), "de".to_string()]));
        let (source, languages) = toon_languages(None, &[], &["de".into(), "fr".into(), "en".into()], &[]);
        assert_eq!((source.as_str(), languages), ("de", vec!["de".to_string(), "en".to_string()]));
        let (source, languages) = toon_languages(Some("xx"), &[], &[], &["jp".into()]);
        assert_eq!((source.as_str(), languages), ("jp", vec!["jp".to_string()]));
        let (source, languages) = toon_languages(None, &[], &[], &[]);
        assert_eq!((source.as_str(), languages), (DEFAULT_SOURCE_LANGUAGE, vec![DEFAULT_SOURCE_LANGUAGE.to_string()]));
    }

    #[test]
    fn the_locale_chain_is_served_then_source_then_languages() {
        assert_eq!(
            locale_chain(Some("en"), "de", &["de".into(), "en".into(), "jp".into()]),
            vec!["en".to_string(), "de".to_string(), "jp".to_string()]
        );
        assert_eq!(locale_chain(None, "de", &["de".into()]), vec!["de".to_string()]);
    }

    #[test]
    fn a_season_script_reference_is_toon_and_season_only() {
        assert_eq!(parse_season_script("season-script:catpope:1"), Some(("catpope", 1)));
        assert_eq!(parse_season_script("season-script:catpope:1:de"), None, "a locale-qualified draft key is no reference");
        assert_eq!(parse_season_script("chapter-script:catpope:3"), None);
        assert_eq!(script_keys("season-script:catpope:1", &["de".into(), "en".into()]),
            vec!["season-script:catpope:1:de".to_string(), "season-script:catpope:1:en".to_string()]);
    }

    fn strings(v: &serde_json::Value) -> Vec<String> {
        v.as_array().map(|a| a.iter().filter_map(|l| l.as_str().map(String::from)).collect()).unwrap_or_default()
    }

    /// the language cases every language runs (server/schema/tables/languages.vectors.json):
    /// missing / null / invalid / duplicate / region entries and a stored key order that is kept, never sorted
    #[test]
    fn the_language_vectors() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/tables/languages.vectors.json")).unwrap();
        for case in file["toonLanguages"].as_array().unwrap() {
            let entry = &case["entry"];
            let (source, languages) = toon_languages(
                entry["sourceLanguage"].as_str(),
                &strings(&entry["languages"]),
                &strings(&entry["titleLocales"]),
                &strings(&entry["i18nLocales"]),
            );
            assert_eq!(source, case["expect"]["source"].as_str().unwrap(), "{case}");
            assert_eq!(languages, strings(&case["expect"]["languages"]), "{case}");
        }
        for case in file["localeChain"].as_array().unwrap() {
            assert_eq!(locale_chain(case["served"].as_str(), case["source"].as_str().unwrap(), &strings(&case["languages"])), strings(&case["expect"]), "{case}");
        }
    }

    /// the script helpers' cases every language runs (server/schema/tables/script.vectors.json)
    #[test]
    fn the_script_vectors() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/tables/script.vectors.json")).unwrap();
        for case in file["scriptKinds"].as_array().unwrap() {
            assert_eq!(is_script_kind(case["kind"].as_str().unwrap()), case["expect"].as_bool().unwrap(), "{case}");
        }
        for case in file["chapterEntities"].as_array().unwrap() {
            assert_eq!(
                chapter_script_entities(
                    case["toon"].as_str().unwrap(),
                    case["chapter"].as_u64().unwrap() as u32,
                    case["season"].as_u64().map(|n| n as u32),
                ),
                strings(&case["expect"]),
                "{case}"
            );
        }
        for case in file["withToonLanguages"].as_array().unwrap() {
            assert_eq!(with_toon_languages(case["source"].as_str().unwrap(), &strings(&case["languages"])), strings(&case["expect"]), "{case}");
        }
        // the full entry write: the entry copy carries `sourceLanguage` + the ordered list (compared in document order
        // and by value – both sides are the same canonical cases)
        let ordered = crate::json::Json::parse(include_str!("../../../server/schema/tables/script.vectors.json")).unwrap();
        for (i, case) in file["withToonLanguagesEntry"].as_array().unwrap().iter().enumerate() {
            let ordered_case = ordered.get("withToonLanguagesEntry").unwrap().as_array().unwrap()[i].clone();
            let got = with_toon_languages_entry(ordered_case.get("entry").unwrap(), case["source"].as_str().unwrap(), &strings(&case["languages"]));
            let expect = ordered_case.get("expect").unwrap();
            assert!(crate::json::deep_equal(&got, expect), "{case}");
            assert_eq!(&got.to_string(), &expect.to_string(), "the entry's stored key order, {case}");
        }
        for case in file["seasonReference"].as_array().unwrap() {
            let expect = case["expect"].as_array().map(|e| (e[0].as_str().unwrap(), e[1].as_u64().unwrap() as u32));
            assert_eq!(parse_season_script(case["reference"].as_str().unwrap()), expect, "{case}");
        }
        for case in file["scriptKeys"].as_array().unwrap() {
            assert_eq!(script_keys(case["reference"].as_str().unwrap(), &strings(&case["locales"])), strings(&case["expect"]), "{case}");
        }
        let kind = |k: &str| match k {
            "chapter" => OutlineKind::Chapter,
            "song" => OutlineKind::Song,
            _ => OutlineKind::Scene,
        };
        for case in file["outlines"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let got = script_outline(text, case["chapter"].as_bool().unwrap());
            let want: Vec<ScriptOutlineItem> = case["expect"]
                .as_array()
                .unwrap()
                .iter()
                .map(|e| ScriptOutlineItem {
                    kind: kind(e["kind"].as_str().unwrap()),
                    line: e["line"].as_u64().unwrap() as usize,
                    number: e["number"].as_u64().unwrap() as u32,
                    heading: e["heading"].as_str().unwrap().to_string(),
                    title: e["title"].as_str().map(String::from),
                    subtitle: e["subtitle"].as_str().map(String::from),
                })
                .collect();
            assert_eq!(got, want, "{case}");
        }
        for case in file["sceneTexts"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let outline = script_outline(text, case["chapter"].as_bool().unwrap());
            assert_eq!(scene_text(text, &outline, case["number"].as_u64().unwrap() as u32), case["expect"].as_str(), "{case}");
        }
    }
}
