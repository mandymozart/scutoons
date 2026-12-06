//! Frame ratios (@scutoons/content content.ts): a slice's frame as `w:h` (`"9:16"`) or `[w, h]`, within 4:1 … 1:4.

use crate::json::Json;

/// the standard slice's width (content.ts DEFAULT_SLICE): the default `frameSliceSize` works at
pub const DEFAULT_SLICE_WIDTH: f64 = 390.0;

/// width / height limits of a frame: 4:1 (widest) … 1:4 (tallest) (content.ts FRAME_RATIO_MIN / FRAME_RATIO_MAX)
pub const FRAME_RATIO_MIN: f64 = 0.25;
pub const FRAME_RATIO_MAX: f64 = 4.0;

/// `Number(text)` the way `parseFrameRatio` uses it: trimmed, a decimal comma for a dot, empty → 0 (JS `Number("")`)
fn js_number(text: &str) -> f64 {
    // JS `replace(',', '.')` swaps the first decimal comma for a dot
    let t = text.trim().replacen(',', ".", 1);
    if t.is_empty() {
        return 0.0;
    }
    // JS Number also reads hex ("0x10"); f64::from_str does not
    if let Some(hex) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) {
        return i64::from_str_radix(hex, 16).map(|v| v as f64).unwrap_or(f64::NAN);
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// `parseFrameRatio` (content.ts): `[w, h]` of a frame ratio ("9:16" or [9, 16]), `None` when it isn't one
pub fn parse_frame_ratio(ratio: &Json) -> Option<(f64, f64)> {
    let pair: Vec<f64> = match ratio {
        Json::String(s) => s.split(':').map(js_number).collect(),
        Json::Array(items) if items.iter().all(|i| matches!(i, Json::Number(_))) => items.iter().filter_map(Json::as_f64).collect(),
        // a non-number member is `NaN` in the TS pair – it fails the `typeof` / finiteness check there
        Json::Array(_) => return None,
        _ => return None,
    };
    if pair.len() != 2 {
        return None;
    }
    let (w, h) = (pair[0], pair[1]);
    if w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() {
        Some((w, h))
    } else {
        None
    }
}

/// `isFrameRatioAllowed` (content.ts): within 4:1 … 1:4
pub fn is_frame_ratio_allowed(ratio: &Json) -> bool {
    let Some((w, h)) = parse_frame_ratio(ratio) else { return false };
    let r = w / h;
    (FRAME_RATIO_MIN - 1e-9..=FRAME_RATIO_MAX + 1e-9).contains(&r)
}

/// `Math.round` the JS way (half towards +∞; Rust's `round` is half away from zero)
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// `frameSliceSize` (content.ts): the slice size for a frame at the slice width (390 × round(390 · h / w))
pub fn frame_slice_size(ratio: &Json, width: f64) -> Option<(f64, f64)> {
    let (w, h) = parse_frame_ratio(ratio)?;
    Some((width, js_round(width * h / w)))
}
