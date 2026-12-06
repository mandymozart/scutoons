//! The 9-point anchor of a text box / placed item (@scutoons/content anchor.ts, owner 2026-10-17, like Figma's 3×3
//! reference point). `rect.x` / `rect.y` are the anchor point's position in % of the slice, `width` / `height` the
//! box's size; no anchor = 'tl' = the top-left corner, exactly the old meaning.

use crate::json::Json;

/// the nine anchors in reading order (anchor.ts ANCHORS)
pub const ANCHORS: [&str; 9] = ["tl", "t", "tr", "l", "c", "r", "bl", "b", "br"];

/// `isAnchor` (anchor.ts)
pub fn is_anchor(value: &Json) -> bool {
    value.as_str().is_some_and(|s| ANCHORS.contains(&s))
}

/// where the anchor sits in the box: 0 = left / top, 0.5 = centre / middle, 1 = right / bottom (anchor.ts AnchorFactors)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorFactors {
    pub ax: f64,
    pub ay: f64,
}

/// `anchorFactors` (anchor.ts): where the anchor sits in the box (an unknown / absent one = top-left)
pub fn anchor_factors(anchor: &Json) -> AnchorFactors {
    let Some(a) = anchor.as_str().filter(|s| ANCHORS.contains(s)) else {
        return AnchorFactors { ax: 0.0, ay: 0.0 };
    };
    let ax = if matches!(a, "t" | "c" | "b") {
        0.5
    } else if a.ends_with('r') {
        1.0
    } else {
        0.0
    };
    let ay = if matches!(a, "l" | "c" | "r") {
        0.5
    } else if a.starts_with('b') {
        1.0
    } else {
        0.0
    };
    AnchorFactors { ax, ay }
}

/// a stored rect in % of the slice (anchor.ts PercentBox); `height` may be absent (an auto-height text box, an item
/// at its icon's ratio)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PercentBox {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: Option<f64>,
}

/// the box's top-left corner and size in % of the slice (anchor.ts's `anchoredRect` answer)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchoredRect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
}

/// `anchoredRect` (anchor.ts): the box's top-left corner and size in % of the slice, from its stored rect and anchor.
/// `height` = the drawn height when the rect has none; without either the vertical anchor counts with 0.
pub fn anchored_rect(rect: &PercentBox, anchor: &Json, height: Option<f64>) -> AnchoredRect {
    let AnchorFactors { ax, ay } = anchor_factors(anchor);
    let h = rect.height.or(height).unwrap_or(0.0);
    AnchoredRect { left: rect.x - rect.width * ax, top: rect.y - h * ay, width: rect.width, height: h }
}
