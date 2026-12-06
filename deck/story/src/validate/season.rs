//! Season and toon kind checks (validate.ts). The neutral validator's frozen-sequence gate stays separate.
//! The adjacent metadata kinds share their private checks here, retaining TS collector order without a new layer.
use super::cover::{check_cover, check_image_path};
use super::{is_date, is_int, js_display, num, path_dots, truthy, Problem};
use crate::json::{Json, Seg};

fn emit(out: &mut Vec<Problem>, level: &'static str, path: Vec<Seg>, message: impl Into<String>) {
    out.push(Problem::new(level, path, message.into()));
}
fn string(v: Option<&Json>) -> Option<&str> {
    v.and_then(Json::as_str)
}
fn nonblank(v: Option<&Json>) -> bool {
    string(v).is_some_and(|s| !s.trim().is_empty())
}
fn video(v: &Json) -> bool {
    v.as_str().is_some_and(|s| {
        [".mp4", ".webm"]
            .iter()
            .any(|e| s.to_ascii_lowercase().ends_with(e))
    })
}
pub(super) fn is_status(v: Option<&Json>) -> bool {
    string(v).is_some_and(|s| ["published", "draft", "coming-soon"].contains(&s))
}
pub(super) fn check_language(
    out: &mut Vec<Problem>,
    value: Option<&Json>,
    locale: &str,
    required: bool,
) {
    if value.is_none() && !required {
        return;
    }
    if !string(value).is_some_and(|s| ["de", "en", "jp", "ko", "es"].contains(&s)) {
        emit(
            out,
            "error",
            vec!["language".into()],
            "language must be one of de, en, jp, ko, es",
        );
    } else if string(value) != Some(locale) {
        emit(
            out,
            "warning",
            vec!["language".into()],
            format!("language is \"{}\" in the {locale} file", js_display(value)),
        );
    }
}
fn check_string_list(out: &mut Vec<Problem>, value: Option<&Json>, path: &[Seg]) {
    let Some(v) = value else { return };
    let dots = path_dots(path);
    match v.as_array() {
        Some(xs) if xs.iter().all(|x| x.as_str().is_some()) => {
            if xs.iter().any(|x| x.as_str().unwrap().trim().is_empty()) {
                emit(
                    out,
                    "warning",
                    path.to_vec(),
                    format!("{dots} has an empty name"),
                );
            }
        }
        _ => emit(
            out,
            "error",
            path.to_vec(),
            format!("{dots} must be a list of names"),
        ),
    }
}
/// `checkSeason`: only this kind layer's checks, not `validateNeutral`'s subsequent published-sequence gate.
pub fn check_season(s: &Json, locale: &str, items: Option<&[String]>) -> Vec<Problem> {
    let mut out = Vec::new();
    if !s.is_object() {
        emit(&mut out, "error", vec![], "season file must be an object");
        return out;
    }
    if !nonblank(s.get("title")) {
        emit(&mut out, "warning", vec!["title".into()], "title is empty");
    }
    if s.has("description") && string(s.get("description")).is_none() {
        emit(
            &mut out,
            "error",
            vec!["description".into()],
            "description must be a string",
        );
    } else if !nonblank(s.get("description")) {
        emit(
            &mut out,
            "warning",
            vec!["description".into()],
            "description (plot) is empty",
        );
    }
    if s.get("number").is_some_and(|x| !is_int(x)) {
        emit(
            &mut out,
            "error",
            vec!["number".into()],
            "number must be an integer",
        );
    }
    if s.get("release").is_some_and(|x| !is_date(x)) {
        emit(
            &mut out,
            "error",
            vec!["release".into()],
            "release must be a date YYYY-MM-DD",
        );
    }
    check_language(&mut out, s.get("language"), locale, false);
    check_string_list(&mut out, s.get("authors"), &["authors".into()]);
    if let Some(cover) = s.get("cover") {
        out.extend(check_cover(cover, None));
    }
    if let Some(d) = s.get("download") {
        if !d.is_object() {
            emit(
                &mut out,
                "error",
                vec!["download".into()],
                "download must be { music?, complete?, image? }",
            );
        } else {
            if d.has("music") && string(d.get("music")).is_none() {
                emit(
                    &mut out,
                    "error",
                    vec!["download".into(), "music".into()],
                    "download.music must be a path",
                );
            }
            if d.get("complete")
                .is_some_and(|x| *x != Json::Null && x.as_str().is_none())
            {
                emit(
                    &mut out,
                    "error",
                    vec!["download".into(), "complete".into()],
                    "download.complete must be a path or null",
                );
            }
            check_image_path(
                d.get("image"),
                &["download".into(), "image".into()],
                false,
                &mut out,
            );
        }
    }
    if let Some(t) = s.get("trailer") {
        if !t.is_object() {
            emit(
                &mut out,
                "error",
                vec!["trailer".into()],
                "trailer must be { loop, poster, variants?, chapter? }",
            );
        } else {
            if !string(t.get("loop")).is_some_and(|x| !x.is_empty()) {
                emit(
                    &mut out,
                    "error",
                    vec!["trailer".into(), "loop".into()],
                    "trailer.loop is missing (an .mp4 on the CDN)",
                );
            } else if !video(t.get("loop").unwrap()) {
                emit(
                    &mut out,
                    "warning",
                    vec!["trailer".into(), "loop".into()],
                    "trailer.loop is not a video path (.mp4, .webm)",
                );
            }
            if t.get("poster").is_none() || string(t.get("poster")) == Some("") {
                emit(
                    &mut out,
                    "error",
                    vec!["trailer".into(), "poster".into()],
                    "trailer.poster is missing (an image on the CDN)",
                );
            } else {
                check_image_path(
                    t.get("poster"),
                    &["trailer".into(), "poster".into()],
                    false,
                    &mut out,
                );
            }
            if let Some(v) = t.get("variants") {
                if !v.is_object() {
                    emit(
                        &mut out,
                        "error",
                        vec!["trailer".into(), "variants".into()],
                        "trailer.variants must be { low?, medium?, high? } video paths",
                    );
                } else {
                    for (level, file) in v.entries().unwrap() {
                        let p = vec!["trailer".into(), "variants".into(), level.as_str().into()];
                        if !["low", "medium", "high"].contains(&level.as_str()) {
                            emit(
                                &mut out,
                                "error",
                                p,
                                format!("unknown quality \"{level}\" (low, medium, high)"),
                            );
                        } else if !video(file) {
                            emit(
                                &mut out,
                                "error",
                                p,
                                "a variant must be a video path (.mp4, .webm)",
                            );
                        }
                    }
                }
            }
            if let Some(sources) = t.get("sources") {
                if let Some(xs) = sources.as_array() {
                    for (i, source) in xs.iter().enumerate() {
                        if !source.is_object()
                            || !string(source.get("src")).is_some_and(|s| !s.is_empty())
                        {
                            emit(
                                &mut out,
                                "error",
                                vec!["trailer".into(), "sources".into(), i.into(), "src".into()],
                                "source.src is missing (an .mp4 on the CDN)",
                            );
                        }
                        if source.is_object()
                            && source.has("media")
                            && string(source.get("media")).is_none()
                        {
                            emit(
                                &mut out,
                                "error",
                                vec!["trailer".into(), "sources".into(), i.into(), "media".into()],
                                "source.media must be a media query string",
                            );
                        }
                    }
                } else {
                    emit(
                        &mut out,
                        "error",
                        vec!["trailer".into(), "sources".into()],
                        "trailer.sources must be a list of { src, media? }",
                    );
                }
            }
            if t.get("chapter")
                .is_some_and(|x| !is_int(x) || num(x).unwrap() < 0.0)
            {
                emit(
                    &mut out,
                    "error",
                    vec!["trailer".into(), "chapter".into()],
                    "trailer.chapter must be a chapter number",
                );
            } else if let Some(xs) = s.get("sequence").and_then(Json::as_array) {
                let zero = Json::parse("0").unwrap();
                let chapter = t
                    .get("chapter")
                    .filter(|x| **x != Json::Null)
                    .unwrap_or(&zero);
                if !xs
                    .iter()
                    .any(|x| super::chapter::same(x.get("number"), Some(chapter)))
                {
                    emit(
                        &mut out,
                        "warning",
                        vec!["trailer".into(), "chapter".into()],
                        format!(
                            "the trailer chapter {} is not in the sequence",
                            js_display(Some(chapter))
                        ),
                    );
                }
            }
        }
    }
    out.extend(super::albums::check_related_items(
        s.get("related_items"),
        items,
    ));
    if let Some(supporters) = s.get("supporters") {
        if let Some(xs) = supporters.as_array() {
            for (i, sup) in xs.iter().enumerate() {
                if !sup.is_object() {
                    emit(
                        &mut out,
                        "error",
                        vec!["supporters".into(), i.into()],
                        "a supporter must be { name, logo?, url? }",
                    );
                    continue;
                }
                if !nonblank(sup.get("name")) {
                    emit(
                        &mut out,
                        "error",
                        vec!["supporters".into(), i.into(), "name".into()],
                        "a supporter needs a name",
                    );
                }
                if sup.has("logo") {
                    check_image_path(
                        sup.get("logo"),
                        &["supporters".into(), i.into(), "logo".into()],
                        false,
                        &mut out,
                    );
                }
                if sup.has("url")
                    && !string(sup.get("url")).is_some_and(|s| {
                        let tail = s
                            .strip_prefix("https://")
                            .or_else(|| s.strip_prefix("http://"));
                        tail.is_some_and(|t| !t.is_empty() && !t.chars().any(char::is_whitespace))
                    })
                {
                    emit(
                        &mut out,
                        "error",
                        vec!["supporters".into(), i.into(), "url".into()],
                        "url must be an http(s) link",
                    );
                }
            }
        } else {
            emit(
                &mut out,
                "error",
                vec!["supporters".into()],
                "supporters must be a list of { name, logo?, url? }",
            );
        }
    }
    if let Some(c) = s.get("credits") {
        if !c.is_object() {
            emit(
                &mut out,
                "error",
                vec!["credits".into()],
                "credits must be { artist?, writer?, music?, sound? }",
            );
        } else {
            for key in ["artist", "music", "sound"] {
                check_string_list(&mut out, c.get(key), &["credits".into(), key.into()]);
            }
            if c.has("writer") && string(c.get("writer")).is_none() {
                emit(
                    &mut out,
                    "error",
                    vec!["credits".into(), "writer".into()],
                    "credits.writer must be a name",
                );
            }
        }
    }
    if let Some(xs) = s.get("sequence").and_then(Json::as_array) {
        let mut numbers = Vec::new();
        for (i, item) in xs.iter().enumerate() {
            if item.has("type") {
                emit(
                    &mut out,
                    "error",
                    vec!["sequence".into(), i.into(), "type".into()],
                    "sequence items have no type any more (chapters only)",
                );
            }
            if !item.get("number").is_some_and(is_int) {
                emit(
                    &mut out,
                    "error",
                    vec!["sequence".into(), i.into()],
                    "sequence item needs a chapter number",
                );
            } else if numbers.contains(&item.get("number").and_then(num).unwrap()) {
                emit(
                    &mut out,
                    "error",
                    vec!["sequence".into(), i.into()],
                    format!(
                        "chapter {} is in the sequence twice",
                        js_display(item.get("number"))
                    ),
                );
            } else {
                numbers.push(item.get("number").and_then(num).unwrap());
            }
            if !is_status(item.get("status")) {
                emit(
                    &mut out,
                    "error",
                    vec!["sequence".into(), i.into(), "status".into()],
                    "status must be published, draft or coming-soon",
                );
            }
        }
    } else {
        emit(
            &mut out,
            "error",
            vec!["sequence".into()],
            "season needs a sequence",
        );
    }
    out
}
/// The published-sequence gate from `validateNeutral`, called once outside its per-locale `checkSeason` loop.
pub fn check_published_sequence(data: &Json, published: Option<&Json>) -> Vec<Problem> {
    let empty = Json::String(String::new());
    super::seasons::frozen_sequence_problems(
        published,
        data.get("sequence"),
        data.get("number")
            .filter(|v| **v != Json::Null)
            .unwrap_or(&empty),
    )
    .into_iter()
    .map(|p| Problem::new("error", p.path, p.message))
    .collect()
}
const COVER_BELONGS: &str = "the cover belongs to the season (season.cover, the season's cover editor in the creator) – a toon is shown with its avatar";
const NEUTRAL: [&str; 6] = [
    "authors",
    "chapters",
    "thumbnail",
    "map",
    "announce",
    "tile",
];
/// `checkToon`: legacy locale settings, not the neutral index entry.
pub fn check_toon(t: &Json, locale: &str) -> Vec<Problem> {
    let mut out = Vec::new();
    if !t.is_object() {
        emit(&mut out, "error", vec![], "toon file must be an object");
        return out;
    }
    if !string(t.get("id")).is_some_and(|s| !s.is_empty()) {
        emit(
            &mut out,
            "error",
            vec!["id".into()],
            "id must be the toon id",
        );
    }
    for key in ["title", "description"] {
        if !nonblank(t.get(key)) {
            emit(
                &mut out,
                "warning",
                vec![key.into()],
                format!("{key} is empty"),
            );
        }
    }
    check_language(&mut out, t.get("language"), locale, true);
    if !t.get("release").is_some_and(is_date) {
        emit(
            &mut out,
            "error",
            vec!["release".into()],
            "release must be a date YYYY-MM-DD",
        );
    }
    if !is_status(t.get("status")) {
        emit(
            &mut out,
            "error",
            vec!["status".into()],
            "status must be one of published, draft, coming-soon",
        );
    }
    if t.has("download") {
        emit(
            &mut out,
            "warning",
            vec!["download".into()],
            "download belongs to a season now (season.download) – the reader ignores it here",
        );
    }
    for field in NEUTRAL {
        if t.has(field) {
            let id = t
                .get("id")
                .filter(|v| truthy(v))
                .map(|v| js_display(Some(v)))
                .unwrap_or_else(|| "<toon>".to_string());
            emit(&mut out, "warning", vec![field.into()], format!("{field} is the same in every language: it belongs to the toon entry (toon:{id}) – the reader ignores it here"));
        }
    }
    if t.has("cover") {
        emit(&mut out, "warning", vec!["cover".into()], COVER_BELONGS);
    }
    out
}
/// `checkToonIndex`: language-neutral settings; locale-map completeness belongs to `validateNeutral`.
pub fn check_toon_index(t: &Json) -> Vec<Problem> {
    let mut out = Vec::new();
    if !t.is_object() {
        emit(&mut out, "error", vec![], "toon entry must be an object");
        return out;
    }
    if !string(t.get("id")).is_some_and(|s| !s.is_empty()) {
        emit(
            &mut out,
            "error",
            vec!["id".into()],
            "id must be the toon id",
        );
    }
    check_string_list(&mut out, t.get("authors"), &["authors".into()]);
    if t.get("chapters").is_some_and(|v| !is_int(v)) {
        emit(
            &mut out,
            "error",
            vec!["chapters".into()],
            "chapters must be an integer",
        );
    }
    if t.has("thumbnail") {
        check_image_path(t.get("thumbnail"), &["thumbnail".into()], false, &mut out);
    }
    if t.has("cover") {
        emit(&mut out, "warning", vec!["cover".into()], COVER_BELONGS);
    }
    if t.has("i18n") {
        emit(
            &mut out,
            "warning",
            vec!["i18n".into()],
            if t.get("title").is_some_and(Json::is_object) {
                "i18n is the old per-language name – drop it, the name is \"title\" (a text per language)"
            } else {
                "i18n is the old per-language name – open the toon settings and save: the name moves into \"title\" (a text per language)"
            },
        );
    }
    if let Some(m) = t.get("map") {
        if !m.is_object() {
            emit(
                &mut out,
                "error",
                vec!["map".into()],
                "map must be the start view { center?: { x, y }, zoom? }",
            );
        } else {
            for key in ["layers", "width", "height"] {
                if m.has(key) {
                    emit(&mut out, "warning", vec!["map".into(), key.into()], format!("map.{key} belongs to the world map (Universe → Map) – the reader ignores it here"));
                }
            }
            if let Some(center) = m.get("center") {
                for key in ["x", "y"] {
                    if center.get(key).and_then(num).is_none() {
                        emit(
                            &mut out,
                            "error",
                            vec!["map".into(), "center".into(), key.into()],
                            format!("map.center.{key} must be a number (world units)"),
                        );
                    }
                }
            }
            if m.get("zoom")
                .is_some_and(|v| !num(v).is_some_and(|n| n > 0.0))
            {
                emit(
                    &mut out,
                    "error",
                    vec!["map".into(), "zoom".into()],
                    "map.zoom must be a positive number",
                );
            }
        }
    }
    if t.get("announce")
        .is_some_and(|v| !matches!(v, Json::Bool(_)))
    {
        emit(
            &mut out,
            "error",
            vec!["announce".into()],
            "announce must be true or false",
        );
    }
    if let Some(tile) = t.get("tile") {
        if !tile.is_object() {
            emit(
                &mut out,
                "error",
                vec!["tile".into()],
                "tile must be { image, color? }",
            );
        } else {
            let empty =
                |v: Option<&Json>| matches!(v, None | Some(Json::Null)) || string(v) == Some("");
            if empty(tile.get("image")) && !empty(tile.get("color")) {
                emit(
                    &mut out,
                    "error",
                    vec!["tile".into(), "image".into()],
                    "tile.image is missing (an image on the CDN)",
                );
            } else {
                check_image_path(
                    tile.get("image"),
                    &["tile".into(), "image".into()],
                    false,
                    &mut out,
                );
            }
            if !empty(tile.get("color")) && !string(tile.get("color")).is_some_and(css_color) {
                emit(
                    &mut out,
                    "error",
                    vec!["tile".into(), "color".into()],
                    "tile.color must be a CSS colour (a name like \"blue\" or #rgb / #rrggbb)",
                );
            }
        }
    }
    out
}
fn css_color(s: &str) -> bool {
    let s = s.trim();
    if let Some(h) = s.strip_prefix('#') {
        return [3, 6].contains(&h.len()) && h.bytes().all(|b| b.is_ascii_hexdigit());
    }
    s.bytes().all(|b| b.is_ascii_alphabetic()) && !s.is_empty()
}
