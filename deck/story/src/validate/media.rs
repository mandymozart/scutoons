//! Language-independent media (@scutoons/content media.ts, owner rule 2026-10-01): images, videos and audio files are
//! shared by every language; text lives only in text fields. A media path with a locale segment (`images/1x/de/…`,
//! `…_en.webp`, `…-de.mp3`) is a smell the validation warns on (`mediaLocaleProblems`).

use super::Problem;
use crate::json::{Json, Seg};

/// file extensions that count as media (media.ts MEDIA_EXTENSION): `.<ext>` at the path's end, any case
const MEDIA_EXTENSIONS: [&str; 18] =
    ["jpeg", "jpg", "png", "webp", "gif", "svg", "avif", "mp4", "webm", "mov", "m4v", "mp3", "m4a", "aac", "ogg", "oga", "wav", "flac"];

/// language codes a locale segment may carry (media.ts LOCALE_CODES: the content languages plus the common ISO 639-1
/// ones and the old jp / kr)
const LOCALE_CODES: [&str; 15] = ["de", "en", "es", "fr", "it", "nl", "pl", "pt", "ru", "tr", "ja", "jp", "ko", "kr", "zh"];

/// `(?:de|en|…)(?:[-_][A-Za-z]{2})?` (media.ts `CODE`), matched whole: a 2-letter code, maybe + `-xx` / `_xx`
fn is_locale_code(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    match lower.len() {
        2 => LOCALE_CODES.contains(&lower.as_str()),
        5 => {
            (lower.as_bytes()[2] == b'-' || lower.as_bytes()[2] == b'_')
                && LOCALE_CODES.contains(&&lower[..2])
                && lower[3..].bytes().all(|b| b.is_ascii_alphabetic())
        }
        _ => false,
    }
}

/// `mediaLocaleSegment` (media.ts): the locale segment of a media path (`de`, `en` …), or `None` when the path has
/// none / is not a media path. A folder named like a locale (`de/`, `en-US/`) or a file name ending in one
/// (`_de.`, `-en.`, `.de.`).
pub fn media_locale_segment(path: &str) -> Option<String> {
    let path = path.trim();
    // MEDIA_EXTENSION: the path ends in a media extension
    let ext = path.rsplit('.').next()?;
    if path.len() == ext.len() || !MEDIA_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
        return None;
    }
    // `(?:^|/)(CODE)/`: a whole folder segment that is a locale code – always left of any file-name match
    let segments: Vec<&str> = path.split('/').collect();
    for segment in &segments[..segments.len() - 1] {
        if is_locale_code(segment) {
            return Some(segment.to_ascii_lowercase());
        }
    }
    // `[._-](CODE)\.[a-z0-9]+$`: the file name ends in `.<code>.<ext>` with a `.` / `_` / `-` before the code
    let (stem, _) = path.rsplit_once('.')?;
    for (i, b) in stem.bytes().enumerate() {
        if b == b'.' || b == b'_' || b == b'-' {
            let candidate = &stem[i + 1..];
            if is_locale_code(candidate) {
                return Some(candidate.to_ascii_lowercase());
            }
        }
    }
    None
}

/// `mediaPathsWithLocale` (media.ts): every media path with a locale segment anywhere in a document, as
/// `(path, value, locale)` rows – `path` appended to `base` like the TS walk appends to `at`
pub fn media_paths_with_locale(data: &Json, base: &[Seg]) -> Vec<(Vec<Seg>, String, String)> {
    let mut out = Vec::new();
    walk(data, base, &mut out);
    out
}

fn walk(value: &Json, at: &[Seg], out: &mut Vec<(Vec<Seg>, String, String)>) {
    match value {
        Json::String(s) => {
            if let Some(locale) = media_locale_segment(s) {
                out.push((at.to_vec(), s.clone(), locale));
            }
        }
        Json::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                let mut next = at.to_vec();
                next.push(Seg::Index(i));
                walk(item, &next, out);
            }
        }
        Json::Object(entries) => {
            for (key, item) in entries {
                let mut next = at.to_vec();
                next.push(Seg::Key(key.clone()));
                walk(item, &next, out);
            }
        }
        _ => {}
    }
}

/// `mediaLocaleMessage` (media.ts): the warning text for one such path – the validator's contract, verbatim
pub fn media_locale_message(value: &str, locale: &str) -> String {
    format!(
        "media path \"{value}\" has a locale segment ({locale}): media are shared by every language – lettering belongs in a text field, not in the file"
    )
}

/// `checkMediaLocale` (validate.ts): the media-locale sweep validateFile runs on every entity that is not a
/// screenplay or a Kanon text (those are plain text, no media paths) – every media path with a locale segment warns
pub fn check_media_locale(data: &Json) -> Vec<Problem> {
    media_paths_with_locale(data, &[])
        .into_iter()
        .map(|(path, value, locale)| Problem::new("warning", path, media_locale_message(&value, &locale)))
        .collect()
}
