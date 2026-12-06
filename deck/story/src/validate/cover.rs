//! Cover lettering layouts (@scutoons/content cover.ts + the `checkCover` / `checkCoverLine` / `checkImagePath` leaf
//! of validate.ts): the cover art is text-free and shared by every language; `lettering` is true / false or a layout
//! per format { square?, portrait? }.

use crate::json::{Json, Seg};
use super::{num, path_dots, truthy, Problem};

/// the formats (cover.ts COVER_FORMATS)
pub const COVER_FORMATS: [&str; 2] = ["square", "portrait"];
/// where a line's text comes from (cover.ts COVER_TEXT_SOURCES)
pub const COVER_TEXT_SOURCES: [&str; 3] = ["toon", "season", "custom"];
/// the text alignments (cover.ts COVER_ALIGNS)
pub const COVER_ALIGNS: [&str; 3] = ["left", "center", "right"];
/// the lettering colours – the design system's palette only (cover.ts COVER_COLORS)
pub const COVER_COLORS: [&str; 6] = ["paper", "ink", "cyan", "purple", "green", "red"];

/// the limits of the numbers (cover.ts COVER_LIMITS)
const COVER_LIMITS: [(&str, f64, f64); 6] =
    [("x", 0.0, 100.0), ("y", 0.0, 100.0), ("size", 1.0, 40.0), ("maxWidth", 5.0, 100.0), ("rotate", -180.0, 180.0), ("skew", -45.0, 45.0)];

/// `coverLetteringOn` (cover.ts): is any lettering on (true or a layout object)?
pub fn cover_lettering_on(lettering: &Json) -> bool {
    lettering == &Json::Bool(true) || lettering.is_object()
}

/// `checkImagePath` (validate.ts): a CDN image path – absent / null / '' is empty (a warning only when `required`),
/// a non-string an error, a non-image extension a warning. The message names the dotted path.
pub(super) fn check_image_path(value: Option<&Json>, path: &[Seg], required: bool, out: &mut Vec<Problem>) {
    let dots = path_dots(path);
    match value.and_then(Json::as_str).filter(|s| !s.is_empty()) {
        Some(s) => {
            let lower = s.to_ascii_lowercase();
            if ![".jpeg", ".jpg", ".png", ".webp", ".gif", ".svg"].iter().any(|ext| lower.ends_with(ext)) {
                out.push(Problem::new("warning", path.to_vec(), format!("{dots} is not an image path (.jpg, .png, .webp, .gif, .svg)")));
            }
        }
        // absent / null / '' → empty (a warning only when required); a non-string is an error
        None if matches!(value, None | Some(Json::Null) | Some(Json::String(_))) => {
            if required {
                out.push(Problem::new("warning", path.to_vec(), format!("{dots} is empty")));
            }
        }
        None => out.push(Problem::new("error", path.to_vec(), format!("{dots} must be a path on the CDN"))),
    }
}

/**
 * `checkCover` (validate.ts): `Cover` (toon entry, season) – square / portrait image paths + `lettering`. `languages`
 * (the toon entry's) → a custom line's missing translations are warnings. Paths from the document (`['cover', …]`).
 */
pub fn check_cover(cover: &Json, languages: Option<&[String]>) -> Vec<Problem> {
    let mut out = Vec::new();
    if !cover.is_object() {
        out.push(Problem::new("error", vec!["cover".into()], "cover must be { square?, portrait?, lettering? }".to_string()));
        return out;
    }
    for key in COVER_FORMATS {
        check_image_path(cover.get(key), &["cover".into(), key.into()], false, &mut out);
    }
    let lettering = cover.get("lettering");
    if lettering.is_some() && !matches!(lettering, Some(Json::Bool(_))) && !cover_lettering_on(lettering.unwrap()) {
        out.push(Problem::new(
            "error",
            vec!["cover".into(), "lettering".into()],
            "cover.lettering must be true, false or a layout { square?: lines, portrait?: lines }".to_string(),
        ));
        return out;
    }
    // `!cover.square && !cover.portrait` (TS): a falsy image ("", false, 0, null) counts as no image
    if lettering.is_some_and(cover_lettering_on) && !cover.get("square").is_some_and(truthy) && !cover.get("portrait").is_some_and(truthy) {
        out.push(Problem::new("warning", vec!["cover".into(), "lettering".into()], "cover.lettering is on, but there is no cover image".to_string()));
    }
    let Some(lettering) = lettering.filter(|l| l.is_object()) else { return out };
    for (key, lines) in lettering.entries().unwrap() {
        let path: Vec<Seg> = vec!["cover".into(), "lettering".into(), key.as_str().into()];
        if !COVER_FORMATS.contains(&key.as_str()) {
            out.push(Problem::new("warning", path, format!("cover.lettering.{key} is unknown – the formats are {}", COVER_FORMATS.join(" and "))));
            continue;
        }
        let Some(lines) = lines.as_array() else {
            out.push(Problem::new("error", path, format!("cover.lettering.{key} must be a list of lines")));
            continue;
        };
        if !lines.is_empty() && !cover.get(key).is_some_and(truthy) {
            out.push(Problem::new("warning", path.clone(), format!("cover.lettering.{key} has lines, but there is no {key} image")));
        }
        for (i, line) in lines.iter().enumerate() {
            let mut p = path.clone();
            p.push(Seg::Index(i));
            check_cover_line(line, &p, languages, &mut out);
        }
    }
    out
}

/// `checkCoverLine` (validate.ts): one line of a cover layout – its text source + geometry (numbers in their limits)
/// + palette colours
fn check_cover_line(line: &Json, path: &[Seg], languages: Option<&[String]>, out: &mut Vec<Problem>) {
    if !line.is_object() {
        out.push(Problem::new("error", path.to_vec(), "a cover line must be { text, x, y, size, maxWidth, … }".to_string()));
        return;
    }
    if !line.get("text").and_then(Json::as_str).is_some_and(|t| COVER_TEXT_SOURCES.contains(&t)) {
        let mut p = path.to_vec();
        p.push("text".into());
        out.push(Problem::new(
            "error",
            p,
            format!("text must be one of {} (the text comes from a text field, never from the image)", COVER_TEXT_SOURCES.join(", ")),
        ));
    }
    if line.get("text").and_then(Json::as_str) == Some("custom") {
        let custom_ok = line
            .get("custom")
            .and_then(Json::entries)
            .is_some_and(|entries| entries.iter().all(|(_, v)| matches!(v, Json::String(_))));
        if !custom_ok {
            let mut p = path.to_vec();
            p.push("custom".into());
            out.push(Problem::new("error", p, "custom must be the text per language { de: \"…\", en: \"…\" }".to_string()));
        } else {
            let custom = line.get("custom").unwrap();
            let check: Vec<String> = match languages {
                Some(l) if !l.is_empty() => l.to_vec(),
                _ => custom.entries().unwrap().iter().map(|(k, _)| k.clone()).collect(),
            };
            let missing: Vec<&str> = check
                .iter()
                .filter(|l| custom.get(l).and_then(Json::as_str).is_none_or(|s| s.trim().is_empty()))
                .map(String::as_str)
                .collect();
            if !missing.is_empty() {
                let mut p = path.to_vec();
                p.push("custom".into());
                out.push(Problem::new("warning", p, format!("the custom text is empty in {}", missing.join(", "))));
            }
        }
    } else if line.get("custom").is_some() {
        let mut p = path.to_vec();
        p.push("custom".into());
        out.push(Problem::new(
            "warning",
            p,
            format!("custom is only used with text \"custom\" (this line shows the {} title)", line.get("text").and_then(Json::as_str).unwrap_or("")),
        ));
    }
    for (key, min, max) in COVER_LIMITS {
        let value = line.get(key);
        let required = key != "rotate" && key != "skew";
        if value.is_none() && !required {
            continue;
        }
        match value.and_then(num) {
            None => {
                let mut p = path.to_vec();
                p.push(key.into());
                out.push(Problem::new("error", p, format!("{key} must be a number")));
            }
            Some(v) if v < min || v > max => {
                let mut p = path.to_vec();
                p.push(key.into());
                out.push(Problem::new("error", p, format!("{key} must be between {min} and {max}")));
            }
            _ => {}
        }
    }
    if let Some(quotes) = line.get("quotes") {
        if !matches!(quotes, Json::Bool(_)) {
            let mut p = path.to_vec();
            p.push("quotes".into());
            out.push(Problem::new("error", p, "quotes must be true or false".to_string()));
        }
    }
    if let Some(align) = line.get("align") {
        if !align.as_str().is_some_and(|a| COVER_ALIGNS.contains(&a)) {
            let mut p = path.to_vec();
            p.push("align".into());
            out.push(Problem::new("error", p, format!("align must be one of {}", COVER_ALIGNS.join(", "))));
        }
    }
    for key in ["color", "outline"] {
        if let Some(v) = line.get(key) {
            if !v.as_str().is_some_and(|c| COVER_COLORS.contains(&c)) {
                let mut p = path.to_vec();
                p.push(key.into());
                out.push(Problem::new("error", p, format!("{key} must be a palette colour: {}", COVER_COLORS.join(", "))));
            }
        }
    }
}
