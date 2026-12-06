//! How a text box is sized (@scutoons/content dialog-fit.ts, owner 2026-10-17, Figma's three modes): `width` = auto
//! width (hugs the text, `rect.width` a max), `height` = auto height, `fixed` = fixed size. No `fit` = what boxes
//! always did: a `rect.height` = fixed size, none = auto height (no migration).

use crate::json::Json;

/// the three sizing modes (dialog-fit.ts DIALOG_FITS)
pub const DIALOG_FITS: [&str; 3] = ["width", "height", "fixed"];

/// `isDialogFit` (dialog-fit.ts)
pub fn is_dialog_fit(value: &Json) -> bool {
    value.as_str().is_some_and(|s| DIALOG_FITS.contains(&s))
}

/// `dialogFit` (dialog-fit.ts): the mode a text box is in – its `fit`, else today's rule (a height = fixed size,
/// none = auto height)
pub fn dialog_fit(d: &Json) -> &'static str {
    if let Some(fit) = d.get("fit").and_then(Json::as_str).filter(|s| DIALOG_FITS.contains(s)) {
        return match fit {
            "width" => "width",
            "fixed" => "fixed",
            _ => "height",
        };
    }
    if d.get("rect").and_then(|r| r.get("height")).is_some_and(|h| matches!(h, Json::Number(_))) {
        "fixed"
    } else {
        "height"
    }
}

/// average advance of a character in em (dialog-fit.ts ADVANCE: IBM Plex Mono 0.6; the lettering font is narrower)
const ADVANCE_MONO: f64 = 0.6;
const ADVANCE_LETTERING: f64 = 0.5;

/**
 * `estimatedWidth` (dialog-fit.ts): an estimate of an auto-width box's drawn width in % of the slice – the longest
 * line × the font's average advance (+ letter spacing) × the size, plus a drawn frame's side padding (1em each),
 * capped by the max width. No measuring; the reader lays it out with CSS.
 */
pub fn estimated_width(d: &Json) -> f64 {
    let boxed = d.get("variant").and_then(Json::as_str).is_some_and(|v| matches!(v, "caption" | "narration" | "lyrics"));
    let font = match d.get("font").and_then(Json::as_str) {
        Some("mono") => "mono",
        Some("lettering") => "lettering",
        _ => {
            if boxed {
                "mono"
            } else {
                "lettering"
            }
        }
    };
    // `d.letterSpacing ?? …`: a present non-number adds onto the advance with `+` – a JS string concatenates → NaN
    let spacing = match d.get("letterSpacing") {
        None | Some(Json::Null) => {
            if font == "lettering" {
                0.03
            } else {
                0.0
            }
        }
        Some(v) => v.as_f64().unwrap_or(f64::NAN),
    };
    let lines: Vec<String> = match d.get("text") {
        Some(Json::Array(items)) => items.iter().map(super::js_text).collect(),
        Some(v) => vec![super::js_text(v)],
        None => vec![String::new()],
    };
    let longest = lines.iter().flat_map(|t| t.split('\n')).map(|l| l.chars().count()).max().unwrap_or(0) as f64;
    let framed = if boxed { d.get("frame") != Some(&Json::Bool(false)) } else { d.get("frame") == Some(&Json::Bool(true)) };
    // `d.size ?? 4`: it multiplies into the width – a string coerces numerically (`"8"` → 8, `"x"` → NaN)
    let size = match d.get("size") {
        None | Some(Json::Null) => 4.0,
        Some(v) => super::to_number(v),
    };
    let advance = if font == "mono" { ADVANCE_MONO } else { ADVANCE_LETTERING };
    let width = (longest * (advance + spacing) + if framed { 2.0 } else { 0.0 }) * size;
    let max = d.get("rect").and_then(|r| r.get("width")).and_then(|w| w.as_f64());
    let width = match max {
        Some(max) if max > 0.0 => width.min(max),
        _ => width,
    };
    super::js_round(width * 100.0) / 100.0
}
