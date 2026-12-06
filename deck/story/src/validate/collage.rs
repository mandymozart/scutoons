//! Collage pieces on slices and scores (@scutoons/content collage.ts): the problem helpers the validator runs –
//! `collageProblems`, `gradientProblems`, `colorationProblems`, with `pieceStyle` / `heavyWeight` / the look resolution
//! they need. The looks' data (COLLAGE_LOOKS) is ported as the table the checks read.

use crate::json::{Json, Seg};
use super::anchor::{is_anchor, ANCHORS};
use super::{is_int, num, truthy, Problem};

/// the 16 CSS blend modes (collage.ts BLEND_MODES)
pub const BLEND_MODES: [&str; 16] = [
    "normal", "multiply", "screen", "overlay", "darken", "lighten", "color-dodge", "color-burn", "hard-light",
    "soft-light", "difference", "exclusion", "hue", "saturation", "color", "luminosity",
];

/// the code looks' ids (collage.ts COLLAGE_LOOKS) – their values below in `code_look`
pub const COLLAGE_LOOK_IDS: [&str; 10] =
    ["ink", "red", "cyan", "negative", "burn", "acid", "sticker", "glow", "ghost", "fade"];

/// the keys a style has (collage.ts PIECE_STYLE_KEYS) – nothing else is copied
pub const PIECE_STYLE_KEYS: [&str; 6] = ["blend", "opacity", "fill", "outline", "shadow", "blur"];

/// how much a host should carry (collage.ts COLLAGE_LIMITS; sizes in % of the piece's width)
pub const COLLAGE_SLICE_PIECES: usize = 12;
pub const COLLAGE_SLICE_HEAVY: i64 = 4;
pub const COLLAGE_SCORE_PIECES: usize = 60;
pub const COLLAGE_SCORE_HEAVY: i64 = 20;
pub const COLLAGE_OUTLINE: f64 = 8.0;
pub const COLLAGE_BLUR: f64 = 20.0;
pub const COLLAGE_SHADOW_BLUR: f64 = 25.0;

/// the picture variants a figure can draw (characters.ts CHARACTER_IMAGE_VARIANTS)
pub const CHARACTER_IMAGE_VARIANTS: [&str; 3] = ["avatar", "portrait", "full"];

/// a code look's values (collage.ts COLLAGE_LOOKS)
fn code_look(id: &str) -> Option<Json> {
    let obj = |entries: Vec<(&str, Json)>| Json::Object(entries.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
    let s = |v: &str| Json::String(v.to_string());
    let n = |v: f64| Json::Number(serde_json::Number::from_f64(v).unwrap());
    let gradient = |from: &str, to: &str| {
        obj(vec![
            ("stops", Json::Array(vec![obj(vec![("at", n(0.0)), ("color", s(from))]), obj(vec![("at", n(100.0)), ("color", s(to))])])),
        ])
    };
    match id {
        "ink" => Some(obj(vec![("fill", s("#111111"))])),
        "red" => Some(obj(vec![("fill", s("#ff1900"))])),
        "cyan" => Some(obj(vec![("fill", s("#00d1ff"))])),
        "negative" => Some(obj(vec![("fill", s("#ffffff")), ("blend", s("difference"))])),
        "burn" => Some(obj(vec![("fill", gradient("#ff1900", "#b300ff")), ("blend", s("multiply"))])),
        "acid" => Some(obj(vec![("fill", gradient("#00d1ff", "#37ff00")), ("blend", s("exclusion"))])),
        "sticker" => Some(obj(vec![
            ("outline", obj(vec![("color", s("#ffffff")), ("width", n(3.0))])),
            ("shadow", obj(vec![("color", s("#111111")), ("x", n(2.0)), ("y", n(2.0)), ("blur", n(0.0)), ("opacity", n(0.8))])),
        ])),
        "glow" => Some(obj(vec![("shadow", obj(vec![("color", s("#00d1ff")), ("x", n(0.0)), ("y", n(0.0)), ("blur", n(6.0))]))])),
        "ghost" => Some(obj(vec![("opacity", n(0.5)), ("blur", obj(vec![("amount", n(3.0))]))])),
        "fade" => Some(obj(vec![("blur", obj(vec![
            ("amount", n(6.0)),
            ("from", obj(vec![("x", n(50.0)), ("y", n(0.0))])),
            ("to", obj(vec![("x", n(50.0)), ("y", n(100.0))])),
        ]))])),
        _ => None,
    }
}

/// `PRESET_ID` (collage.ts): `^(?!(?:ink|…|none)$)[a-z][a-z0-9-]{0,39}$` – a slug that is no code look's id nor 'none'
fn is_preset_id(id: &str) -> bool {
    id.len() <= 40
        && !id.is_empty()
        && id.as_bytes()[0].is_ascii_lowercase()
        && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && id != "none"
        && !COLLAGE_LOOK_IDS.contains(&id)
}

/// `customPreset` (collage.ts): the first entry of `presets` with that id (a deleted one still is one)
fn custom_preset<'a>(id: Option<&Json>, presets: Option<&'a Json>) -> Option<&'a Json> {
    let id = id?.as_str()?;
    if !is_preset_id(id) {
        return None;
    }
    presets?.as_array()?.iter().find(|entry| entry.is_object() && entry.get("id").and_then(Json::as_str) == Some(id))
}

/// `collageLook` (collage.ts): the look `id` names – a code look first, else a custom preset
fn collage_look<'a>(id: Option<&Json>, presets: Option<&'a Json>) -> Option<Json> {
    let id = id?.as_str()?;
    code_look(id).or_else(|| custom_preset(Some(&Json::String(id.to_string())), presets).cloned())
}

/// `pieceStyle` (collage.ts): the piece's style as drawn – `{ ...look, ...piece.style }`, nulls (= off) dropped
fn piece_style(preset: Option<&Json>, style: Option<&Json>, presets: Option<&Json>) -> Json {
    let look = collage_look(preset, presets).unwrap_or(Json::Object(vec![]));
    let mut merged = Vec::new();
    for key in PIECE_STYLE_KEYS {
        let value = if style.is_some_and(|s| s.has(key)) {
            style.and_then(|s| s.get(key))
        } else if look.has(key) {
            look.get(key)
        } else {
            None
        };
        if let Some(v) = value {
            if !matches!(v, Json::Null) {
                merged.push((key.to_string(), v.clone()));
            }
        }
    }
    Json::Object(merged)
}

/// `heavyWeight` (collage.ts): what a style costs to draw – outline 1, shadow 1, blur 1, a progressive blur 2
fn heavy_weight(style: Option<&Json>) -> i64 {
    let Some(style) = style else { return 0 };
    let mut weight = 0;
    if style.get("outline").is_some_and(truthy) && num(style.get("outline").unwrap().get("width").unwrap_or(&Json::Null)).is_some_and(|w| w > 0.0) {
        weight += 1;
    }
    if style.get("shadow").is_some_and(truthy) {
        weight += 1;
    }
    if let Some(blur) = style.get("blur").filter(|b| truthy(b)) {
        if num(blur.get("amount").unwrap_or(&Json::Null)).is_some_and(|a| a > 0.0) {
            let progressive = blur.get("from").is_some_and(truthy) && blur.get("to").is_some_and(truthy);
            weight += if progressive { 2 } else { 1 };
        }
    }
    weight
}

/// a colour the renderer may write into CSS (collage.ts `isPieceColor`): #rgb | #rrggbb
pub fn is_piece_color(v: &Json) -> bool {
    v.as_str().is_some_and(|s| {
        s.starts_with('#') && (s.len() == 4 || s.len() == 7) && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// the files a piece can draw (collage.ts PIECE_FILE): `.<ext>` at the path's end, any case
fn is_piece_file(src: &str) -> bool {
    let lower = src.trim().to_ascii_lowercase();
    [".svg", ".webp", ".png", ".jpeg", ".jpg", ".gif", ".avif"].iter().any(|ext| lower.ends_with(ext))
}

/// the host the pieces live on (slice's `pieces` / a score's `collage`)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollageHost {
    Slice,
    Score,
}

/// a custom preset's name for messages (collage.ts `presetLabel`: its id when it has none)
fn preset_label(preset: &Json) -> String {
    preset
        .get("name")
        .and_then(Json::as_str)
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_string())
        .or_else(|| preset.get("id").and_then(Json::as_str).map(String::from))
        .unwrap_or_default()
}

/**
 * `collageProblems` (collage.ts): the problems of a host's pieces (slices: `checkSlice`; scores: `validateContainers`).
 * `pieces` = the stored `pieces` (`None` = absent → no problems); `presets` = the `colorations` list, `None` = unknown
 * ids are not judged (the catalog's checks). Paths are relative to the pieces list.
 */
pub fn collage_problems(pieces: Option<&Json>, host: CollageHost, presets: Option<&Json>) -> Vec<Problem> {
    let mut out: Vec<Problem> = Vec::new();
    let Some(pieces) = pieces else { return out };
    let Some(list) = pieces.as_array() else {
        out.push(Problem::new("error", vec![], "pieces must be a list".to_string()));
        return out;
    };
    let mut seen: Vec<&str> = Vec::new();
    let mut heavy: i64 = 0;
    for (i, p) in list.iter().enumerate() {
        if !p.is_object() {
            out.push(Problem::new("error", vec![i.into()], "a piece must be an object".to_string()));
            continue;
        }
        match p.get("id").and_then(Json::as_str).filter(|s| !s.is_empty()) {
            None => out.push(Problem::new("error", vec![i.into(), "id".into()], "the piece has no id".to_string())),
            Some(id) if seen.contains(&id) => {
                out.push(Problem::new("error", vec![i.into(), "id".into()], format!("piece id \"{id}\" is used twice")))
            }
            Some(id) => seen.push(id),
        }
        if !p.get("src").and_then(Json::as_str).is_some_and(|s| is_piece_file(s)) {
            out.push(Problem::new(
                "error",
                vec![i.into(), "src".into()],
                "src must be a picture file (.svg, .webp, .png, .jpg, .gif, .avif)".to_string(),
            ));
        }
        if num(p.get("ratio").unwrap_or(&Json::Null)).is_none_or(|r| r <= 0.0) {
            out.push(Problem::new("error", vec![i.into(), "ratio".into()], "ratio must be the file's width ÷ height (> 0)".to_string()));
        }
        piece_rect(p.get("rect"), &[Seg::Index(i), "rect".into()], &mut out);
        if let Some(a) = p.get("anchor") {
            if !is_anchor(a) {
                out.push(Problem::new("error", vec![i.into(), "anchor".into()], format!("anchor must be one of {}", ANCHORS.join(", "))));
            }
        }
        if let Some(r) = p.get("rotation") {
            if num(r).is_none() {
                out.push(Problem::new("error", vec![i.into(), "rotation".into()], "rotation must be a number (degrees)".to_string()));
            }
        }
        if let Some(figure) = p.get("figure") {
            piece_figure(figure, &[Seg::Index(i), "figure".into()], &mut out);
        }
        if let Some(preset) = p.get("preset") {
            if !matches!(preset, Json::String(_)) {
                out.push(Problem::new("error", vec![i.into(), "preset".into()], "preset must be a look id".to_string()));
            } else if matches!(presets, Some(Json::Array(_))) && preset.as_str().and_then(code_look).is_none() {
                // NB: TS checks `collageLook(p.preset)` WITHOUT the presets list here – a code look's id is always
                // fine, any other id is judged against `presets` (in it = fine, deleted or unknown = a warning)
                match custom_preset(Some(preset), presets) {
                    None => out.push(Problem::new(
                        "warning",
                        vec![i.into(), "preset".into()],
                        format!("unknown preset \"{}\" – the piece is drawn without it", preset.as_str().unwrap()),
                    )),
                    Some(custom) if custom.get("removed") == Some(&Json::Bool(true)) => out.push(Problem::new(
                        "warning",
                        vec![i.into(), "preset".into()],
                        format!("the preset \"{}\" was deleted – the piece still draws it; pick another", preset_label(custom)),
                    )),
                    _ => {}
                }
            }
        }
        if let Some(style) = p.get("style") {
            if !style.is_object() {
                out.push(Problem::new("error", vec![i.into(), "style".into()], "style must be { blend?, opacity?, fill?, outline?, shadow?, blur? }".to_string()));
            } else {
                style_problems(style, &[Seg::Index(i), "style".into()], &mut out);
            }
        }
        if host == CollageHost::Slice {
            if p.get("at").is_some() {
                out.push(Problem::new(
                    "error",
                    vec![i.into(), "at".into()],
                    "at is for score pieces (a bar) – a slice piece is placed by rect alone".to_string(),
                ));
            }
            if p.get("behind").is_some() {
                out.push(Problem::new("error", vec![i.into(), "behind".into()], "behind is for score pieces – slice pieces always lie on the picture".to_string()));
            }
        } else {
            score_at(p.get("at"), &[Seg::Index(i), "at".into()], &mut out);
            if let Some(b) = p.get("behind") {
                if !matches!(b, Json::Bool(_)) {
                    out.push(Problem::new("error", vec![i.into(), "behind".into()], "behind must be true or false".to_string()));
                }
            }
        }
        heavy += heavy_weight(Some(&piece_style(p.get("preset"), p.get("style").filter(|s| s.is_object()), presets)));
    }
    let (pieces_max, heavy_max) = match host {
        CollageHost::Slice => (COLLAGE_SLICE_PIECES, COLLAGE_SLICE_HEAVY),
        CollageHost::Score => (COLLAGE_SCORE_PIECES, COLLAGE_SCORE_HEAVY),
    };
    if list.len() > pieces_max {
        out.push(Problem::new("warning", vec![], format!("{} pieces – more than {} may be slow on phones", list.len(), pieces_max)));
    }
    if heavy > heavy_max {
        out.push(Problem::new("warning", vec![], format!("outlines, shadows and blurs weigh {heavy} (more than {heavy_max}) – slow on phones")));
    }
    out
}

fn piece_rect(rect: Option<&Json>, path: &[Seg], out: &mut Vec<Problem>) {
    let Some(rect) = rect.filter(|r| r.is_object()) else {
        out.push(Problem::new("error", path.to_vec(), "rect { x, y, width } is missing".to_string()));
        return;
    };
    for key in ["x", "y", "width"] {
        if num(rect.get(key).unwrap_or(&Json::Null)).is_none() {
            let mut p = path.to_vec();
            p.push(key.into());
            out.push(Problem::new("error", p, format!("rect.{key} must be a number")));
        }
    }
    if num(rect.get("width").unwrap_or(&Json::Null)).is_some_and(|w| w <= 0.0) {
        let mut p = path.to_vec();
        p.push("width".into());
        out.push(Problem::new("error", p, "rect.width must be > 0".to_string()));
    }
    if rect.get("height").is_some() {
        let mut p = path.to_vec();
        p.push("height".into());
        out.push(Problem::new("error", p, "a piece has no height – it follows the file's ratio (never distorted)".to_string()));
    }
}

fn piece_figure(figure: &Json, path: &[Seg], out: &mut Vec<Problem>) {
    if !figure.is_object() {
        out.push(Problem::new("error", path.to_vec(), "figure must be { id, persona?, look?, mood?, view }".to_string()));
        return;
    }
    if figure.get("id").and_then(Json::as_str).is_none_or(|s| s.is_empty()) {
        let mut p = path.to_vec();
        p.push("id".into());
        out.push(Problem::new("error", p, "figure.id must be a character id".to_string()));
    }
    for key in ["persona", "look", "mood"] {
        if figure.get(key).is_some_and(|v| !matches!(v, Json::String(_))) {
            let mut p = path.to_vec();
            p.push(key.into());
            out.push(Problem::new("error", p, format!("figure.{key} must be a string")));
        }
    }
    if !figure.get("view").and_then(Json::as_str).is_some_and(|v| CHARACTER_IMAGE_VARIANTS.contains(&v)) {
        let mut p = path.to_vec();
        p.push("view".into());
        out.push(Problem::new("error", p, format!("figure.view must be one of {}", CHARACTER_IMAGE_VARIANTS.join(", "))));
    }
}

fn score_at(at: Option<&Json>, path: &[Seg], out: &mut Vec<Problem>) {
    let Some(at) = at.filter(|a| a.is_object()) else {
        out.push(Problem::new("error", path.to_vec(), "a score piece needs at { bar } (the bar it sticks to)".to_string()));
        return;
    };
    if at.get("bar").and_then(Json::as_str).is_none_or(|s| s.trim().is_empty()) {
        let mut p = path.to_vec();
        p.push("bar".into());
        out.push(Problem::new("error", p, "at.bar must be the bar number as the file writes it (\"12\", \"6a\")".to_string()));
    }
    for key in ["nth", "staff"] {
        if let Some(v) = at.get(key) {
            if !(is_int(v) && num(v).unwrap() >= 1.0) {
                let mut p = path.to_vec();
                p.push(key.into());
                let msg = if key == "nth" { "at.nth must be a whole number ≥ 1" } else { "at.staff must be a whole number ≥ 1 (from the top)" };
                out.push(Problem::new("error", p, msg.to_string()));
            }
        }
    }
    if let Some(page) = at.get("page") {
        if !matches!(page, Json::Bool(_)) {
            let mut p = path.to_vec();
            p.push("page".into());
            out.push(Problem::new("error", p, "at.page must be true or false".to_string()));
        }
    }
}

fn color(value: &Json, path: &[Seg], out: &mut Vec<Problem>) {
    if !is_piece_color(value) {
        out.push(Problem::new("error", path.to_vec(), "a colour is #rgb or #rrggbb".to_string()));
    }
}

fn point(value: &Json, path: &[Seg], out: &mut Vec<Problem>) {
    if !value.is_object() || num(value.get("x").unwrap_or(&Json::Null)).is_none() || num(value.get("y").unwrap_or(&Json::Null)).is_none() {
        out.push(Problem::new("error", path.to_vec(), "a point is { x, y } in % of the piece".to_string()));
    }
}

fn unit(v: &Json) -> bool {
    num(v).is_some_and(|v| (0.0..=1.0).contains(&v))
}

/// a piece's own style or a custom preset (collage.ts `styleProblems`; the code looks are known to be right)
fn style_problems(style: &Json, path: &[Seg], out: &mut Vec<Problem>) {
    if let Some(blend) = style.get("blend") {
        if !blend.as_str().is_some_and(|b| BLEND_MODES.contains(&b)) {
            let mut p = path.to_vec();
            p.push("blend".into());
            out.push(Problem::new("error", p, format!("blend must be one of {}", BLEND_MODES.join(", "))));
        }
    }
    if let Some(opacity) = style.get("opacity") {
        if !unit(opacity) {
            let mut p = path.to_vec();
            p.push("opacity".into());
            out.push(Problem::new("error", p, "opacity must be 0…1".to_string()));
        }
    }
    if let Some(fill) = style.get("fill") {
        let mut p = path.to_vec();
        p.push("fill".into());
        if matches!(fill, Json::String(_)) {
            color(fill, &p, out);
        } else if fill.is_object() {
            gradient_problems_at(fill, &p, out);
        } else if !matches!(fill, Json::Null) {
            out.push(Problem::new("error", p, "fill must be a colour, a gradient { angle?, stops } or null".to_string()));
        }
    }
    if let Some(outline) = style.get("outline") {
        let mut p = path.to_vec();
        p.push("outline".into());
        if outline.is_object() {
            let mut c = p.clone();
            c.push("color".into());
            color(outline.get("color").unwrap_or(&Json::Null), &c, out);
            let mut w = p.clone();
            w.push("width".into());
            match num(outline.get("width").unwrap_or(&Json::Null)) {
                None => out.push(Problem::new("error", w, "outline.width must be a number ≥ 0 (% of the piece)".to_string())),
                Some(width) if width < 0.0 => {
                    out.push(Problem::new("error", w, "outline.width must be a number ≥ 0 (% of the piece)".to_string()))
                }
                Some(width) if width > COLLAGE_OUTLINE => out.push(Problem::new(
                    "warning",
                    w,
                    format!("an outline over {COLLAGE_OUTLINE} % of the piece gets boxy corners"),
                )),
                _ => {}
            }
        } else if !matches!(outline, Json::Null) {
            out.push(Problem::new("error", p, "outline must be { color, width } or null".to_string()));
        }
    }
    if let Some(shadow) = style.get("shadow") {
        let mut p = path.to_vec();
        p.push("shadow".into());
        if shadow.is_object() {
            let mut c = p.clone();
            c.push("color".into());
            color(shadow.get("color").unwrap_or(&Json::Null), &c, out);
            for key in ["x", "y"] {
                if num(shadow.get(key).unwrap_or(&Json::Null)).is_none() {
                    let mut q = p.clone();
                    q.push(key.into());
                    out.push(Problem::new("error", q, format!("shadow.{key} must be a number (% of the piece)")));
                }
            }
            let mut b = p.clone();
            b.push("blur".into());
            match num(shadow.get("blur").unwrap_or(&Json::Null)) {
                None => out.push(Problem::new("error", b, "shadow.blur must be a number ≥ 0 (% of the piece)".to_string())),
                Some(blur) if blur < 0.0 => {
                    out.push(Problem::new("error", b, "shadow.blur must be a number ≥ 0 (% of the piece)".to_string()))
                }
                Some(blur) if blur > COLLAGE_SHADOW_BLUR => out.push(Problem::new(
                    "warning",
                    b,
                    format!("a shadow blur over {COLLAGE_SHADOW_BLUR} % of the piece is slow on phones"),
                )),
                _ => {}
            }
            if let Some(opacity) = shadow.get("opacity") {
                if !unit(opacity) {
                    let mut q = p.clone();
                    q.push("opacity".into());
                    out.push(Problem::new("error", q, "shadow.opacity must be 0…1".to_string()));
                }
            }
        } else if !matches!(shadow, Json::Null) {
            out.push(Problem::new("error", p, "shadow must be { color, x, y, blur, opacity? } or null".to_string()));
        }
    }
    if let Some(blur) = style.get("blur") {
        let mut p = path.to_vec();
        p.push("blur".into());
        if blur.is_object() {
            let mut a = p.clone();
            a.push("amount".into());
            match num(blur.get("amount").unwrap_or(&Json::Null)) {
                None => out.push(Problem::new("error", a, "blur.amount must be a number ≥ 0 (% of the piece)".to_string())),
                Some(amount) if amount < 0.0 => {
                    out.push(Problem::new("error", a, "blur.amount must be a number ≥ 0 (% of the piece)".to_string()))
                }
                Some(amount) if amount > COLLAGE_BLUR => out.push(Problem::new(
                    "warning",
                    a,
                    format!("a blur over {COLLAGE_BLUR} % of the piece is slow on phones"),
                )),
                _ => {}
            }
            if blur.get("from").is_some() != blur.get("to").is_some() {
                out.push(Problem::new("error", p.clone(), "a ramp needs both from and to (or neither: an even blur)".to_string()));
            }
            if let Some(from) = blur.get("from") {
                let mut q = p.clone();
                q.push("from".into());
                point(from, &q, out);
            }
            if let Some(to) = blur.get("to") {
                let mut q = p.clone();
                q.push("to".into());
                point(to, &q, out);
            }
        } else if !matches!(blur, Json::Null) {
            out.push(Problem::new("error", p, "blur must be { amount, from?, to? } or null".to_string()));
        }
    }
}

/// `gradientProblems` (collage.ts; also the text boxes' gradient paints, validate.ts): a gradient's angle and stops.
/// `path` is the fill's place.
pub fn gradient_problems(fill: &Json, path: &[Seg]) -> Vec<Problem> {
    let mut out = Vec::new();
    gradient_problems_at(fill, path, &mut out);
    out
}

fn gradient_problems_at(fill: &Json, path: &[Seg], out: &mut Vec<Problem>) {
    if let Some(angle) = fill.get("angle") {
        if num(angle).is_none() {
            let mut p = path.to_vec();
            p.push("angle".into());
            out.push(Problem::new("error", p, "angle must be a number (CSS degrees)".to_string()));
        }
    }
    let Some(stops) = fill.get("stops").and_then(Json::as_array) else {
        let mut p = path.to_vec();
        p.push("stops".into());
        out.push(Problem::new("error", p, "a gradient needs at least 2 stops".to_string()));
        return;
    };
    if stops.len() < 2 {
        let mut p = path.to_vec();
        p.push("stops".into());
        out.push(Problem::new("error", p, "a gradient needs at least 2 stops".to_string()));
        return;
    }
    let mut last = f64::NEG_INFINITY;
    for (i, stop) in stops.iter().enumerate() {
        let mut at = path.to_vec();
        at.extend(["stops".into(), Seg::Index(i)]);
        if !stop.is_object() {
            out.push(Problem::new("error", at, "a stop is { at, color, opacity? }".to_string()));
            continue;
        }
        match num(stop.get("at").unwrap_or(&Json::Null)) {
            Some(v) if (0.0..=100.0).contains(&v) => {
                if v < last {
                    let mut p = at.clone();
                    p.push("at".into());
                    out.push(Problem::new("error", p, "stops must be in ascending order".to_string()));
                } else {
                    last = v;
                }
            }
            _ => {
                let mut p = at.clone();
                p.push("at".into());
                out.push(Problem::new("error", p, "stop.at must be 0…100 (% along the line)".to_string()));
            }
        }
        let mut c = at.clone();
        c.push("color".into());
        color(stop.get("color").unwrap_or(&Json::Null), &c, out);
        if let Some(opacity) = stop.get("opacity") {
            if !unit(opacity) {
                let mut p = at.clone();
                p.push("opacity".into());
                out.push(Problem::new("error", p, "stop.opacity must be 0…1".to_string()));
            }
        }
    }
}

/**
 * `colorationProblems` (collage.ts; validateFile 'colorations'): the problems of the presets document – paths from the
 * document root. Errors: not `{ presets: [] }`, a bad or repeated id, no name, `removed` not a boolean, a bad style
 * value. Warnings: two shown presets with one name, the effect sizes.
 */
pub fn coloration_problems(doc: &Json) -> Vec<Problem> {
    let mut out = Vec::new();
    let Some(presets) = doc.get("presets").and_then(Json::as_array).filter(|_| doc.is_object()) else {
        out.push(Problem::new("error", vec![], "the presets document is { presets: [...] }".to_string()));
        return out;
    };
    let mut ids: Vec<&str> = Vec::new();
    let mut shown: Vec<String> = Vec::new();
    for (i, preset) in presets.iter().enumerate() {
        let path: Vec<Seg> = vec!["presets".into(), i.into()];
        if !preset.is_object() {
            out.push(Problem::new("error", path, "a preset must be an object".to_string()));
            continue;
        }
        let id = preset.get("id");
        let reserved = id.and_then(Json::as_str).is_some_and(|s| s == "none" || COLLAGE_LOOK_IDS.contains(&s));
        let mut p = path.clone();
        p.push("id".into());
        if reserved {
            out.push(Problem::new("error", p, format!("\"{}\" is reserved for a built-in look", super::js_text(id.unwrap()))));
        } else if id.and_then(Json::as_str).is_none_or(|s| !is_preset_id(s)) {
            out.push(Problem::new("error", p, "a preset id is a slug: a–z, then up to 39 of a–z, 0–9, -".to_string()));
        } else if ids.contains(&id.and_then(Json::as_str).unwrap()) {
            out.push(Problem::new("error", p, format!("preset id \"{}\" is used twice", id.and_then(Json::as_str).unwrap())));
        } else {
            ids.push(id.and_then(Json::as_str).unwrap());
        }
        let mut p = path.clone();
        p.push("name".into());
        match preset.get("name").and_then(Json::as_str).filter(|s| !s.trim().is_empty()) {
            None => out.push(Problem::new("error", p, "a preset needs a name".to_string())),
            Some(name) if preset.get("removed") != Some(&Json::Bool(true)) => {
                let lower = name.trim().to_lowercase();
                if shown.contains(&lower) {
                    out.push(Problem::new("warning", p, format!("two presets are called \"{}\"", name.trim())));
                }
                shown.push(lower);
            }
            _ => {}
        }
        if let Some(removed) = preset.get("removed") {
            if !matches!(removed, Json::Bool(_)) {
                let mut p = path.clone();
                p.push("removed".into());
                out.push(Problem::new("error", p, "removed must be true or false".to_string()));
            }
        }
        style_problems(preset, &path, &mut out);
    }
    out
}
