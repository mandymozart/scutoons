//! What may cross a slice's edge (@scutoons/content slice-edges.ts, agents/research/TEXT-ACROSS-SLICES.md §3, §7): a
//! group is one continuous strip, its slices the background tiles; a text box, an item or an area is anchored on a
//! slice but may reach over its edges. Only the layout's WINDOW cuts it: a vertical group cuts left / right (the
//! column), a strip / endless band cuts top / bottom (the screen); the group's / strip's ends cut too. The one real
//! geometry module of the leaf batch.

use crate::json::Json;
use super::anchor::{anchored_rect, PercentBox};
use super::dialog_fit::{dialog_fit, estimated_width};
use super::num;

/// the standard slice's px (content.ts DEFAULT_SLICE)
pub const DEFAULT_SLICE_WIDTH: f64 = 390.0;
pub const DEFAULT_SLICE_HEIGHT: f64 = 624.0;

/// the group's axis (slice-edges.ts GroupAxis): vertical stacks the slices, a strip / endless band lays them side by side
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupAxis {
    Vertical,
    Strip,
    Endless,
}

impl GroupAxis {
    pub fn as_str(self) -> &'static str {
        match self {
            GroupAxis::Vertical => "vertical",
            GroupAxis::Strip => "strip",
            GroupAxis::Endless => "endless",
        }
    }
}

/// `groupAxis` (slice-edges.ts): a group's axis from its renderer (`horizontal` + `params.endless` = the band)
pub fn group_axis(group: &Json) -> GroupAxis {
    let Some(r) = group.get("renderer").filter(|r| r.is_object()) else { return GroupAxis::Vertical };
    if r.get("type").and_then(Json::as_str) != Some("horizontal") {
        return GroupAxis::Vertical;
    }
    if r.get("params").and_then(|p| p.get("endless")) == Some(&Json::Bool(true)) {
        GroupAxis::Endless
    } else {
        GroupAxis::Strip
    }
}

/// how a slice's edge behaves: open (crossable), or the window that cuts there (slice-edges.ts SliceEdge / SliceEdges)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliceEdges {
    pub top: &'static str,
    pub right: &'static str,
    pub bottom: &'static str,
    pub left: &'static str,
}

/// `sliceEdges` (slice-edges.ts): the edges of slice `index` of `group` (its slices in order)
pub fn slice_edges(group: &Json, index: usize) -> SliceEdges {
    let count = group.get("slices").and_then(Json::as_array).map(|s| s.len()).unwrap_or(0);
    let first = index == 0;
    let last = index + 1 >= count;
    match group_axis(group) {
        GroupAxis::Endless => SliceEdges { top: "screen", bottom: "screen", left: "open", right: "open" },
        GroupAxis::Strip => SliceEdges {
            top: "screen",
            bottom: "screen",
            left: if first { "strip-end" } else { "open" },
            right: if last { "strip-end" } else { "open" },
        },
        GroupAxis::Vertical => SliceEdges {
            top: if first { "group-end" } else { "open" },
            bottom: if last { "group-end" } else { "open" },
            left: "column",
            right: "column",
        },
    }
}

/// an overlay's box in % of its slice (slice-edges.ts EdgeBox); `height` None = unknown (an auto-height text box)
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgeBox {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: Option<f64>,
}

/// `dialogBox` (slice-edges.ts): a text box's drawn box (its anchor; auto width: the estimated text width),
/// None when its rect is incomplete
pub fn dialog_box(d: &Json) -> Option<EdgeBox> {
    let rect = d.get("rect").filter(|r| r.is_object())?;
    let (x, y) = (num(rect.get("x").unwrap_or(&Json::Null))?, num(rect.get("y").unwrap_or(&Json::Null))?);
    let fit = dialog_fit(d);
    let width = if fit == "width" { Some(estimated_width(d)) } else { num(rect.get("width").unwrap_or(&Json::Null)) }?;
    let height = if fit == "height" { None } else { num(rect.get("height").unwrap_or(&Json::Null)) };
    let box_ = anchored_rect(&PercentBox { x, y, width, height }, &d.get("anchor").cloned().unwrap_or(Json::Null), None);
    Some(EdgeBox { left: box_.left, top: box_.top, width, height })
}

/// `rectBox` (slice-edges.ts): a placed item's / an area's box (`rect` with width, height optional), None when incomplete
pub fn rect_box(rect: Option<&Json>, anchor: &Json) -> Option<EdgeBox> {
    let rect = rect.filter(|r| r.is_object())?;
    let x = num(rect.get("x").unwrap_or(&Json::Null))?;
    let y = num(rect.get("y").unwrap_or(&Json::Null))?;
    let width = num(rect.get("width").unwrap_or(&Json::Null))?;
    let height = num(rect.get("height").unwrap_or(&Json::Null));
    let box_ = anchored_rect(&PercentBox { x, y, width, height }, anchor, None);
    Some(EdgeBox { left: box_.left, top: box_.top, width, height })
}

/// `crossedEdges` (slice-edges.ts): the sides a box reaches past (0.5 % of slack), each with its edge
pub fn crossed_edges(box_: &EdgeBox, edges: &SliceEdges) -> Vec<(&'static str, &'static str)> {
    let mut out = Vec::new();
    if box_.left < -0.5 {
        out.push(("left", edges.left));
    }
    if box_.left + box_.width > 100.5 {
        out.push(("right", edges.right));
    }
    if box_.top < -0.5 {
        out.push(("top", edges.top));
    }
    if let Some(height) = box_.height {
        if box_.top + height > 100.5 {
            out.push(("bottom", edges.bottom));
        }
    }
    out
}

/// `edgeReason` (slice-edges.ts): what a cut edge is, for a message – verbatim
pub fn edge_reason(edge: &str, side: &str) -> String {
    match edge {
        "column" => format!("past the slice's {side} side – the reader's column cuts it there"),
        "screen" => format!("past the slice's {side} – a horizontal group is one screen high, the screen cuts it"),
        "strip-end" => format!("past the strip's {} – nothing is there, the reader cuts it", if side == "left" { "start" } else { "end" }),
        "group-end" => format!(
            "{} – outside the group, the reader cuts it",
            if side == "top" { "above the group's first slice" } else { "below the group's last slice" }
        ),
        _ => String::new(),
    }
}

/// a text as one line (slice-edges.ts `lineOf`): a string, a string[] (paragraphs) or a locale map's first text
fn line_of(v: &Json) -> String {
    match v {
        Json::String(s) => s.clone(),
        Json::Array(items) => items.iter().filter_map(Json::as_str).collect::<Vec<_>>().join(" "),
        Json::Object(entries) => entries
            .iter()
            .find_map(|(_, v)| v.as_str().filter(|s| !s.trim().is_empty()).map(String::from))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// the first words of a text box (slice-edges.ts `firstWords`), for a message
fn first_words(d: &Json) -> String {
    let t: String = line_of(d.get("text").unwrap_or(&Json::Null)).split_whitespace().collect::<Vec<_>>().join(" ");
    // JS `t.length > 24` / `t.slice(0, 22)` count UTF-16 units
    let utf16_len = |s: &str| s.chars().map(|c| c.len_utf16()).sum::<usize>();
    if utf16_len(&t) > 24 {
        let mut units = 0;
        let cut: String = t.chars().take_while(|c| {
            units += c.len_utf16();
            units <= 22
        }).collect();
        format!("{cut}…")
    } else if !t.is_empty() {
        t
    } else {
        d.get("id").and_then(Json::as_str).unwrap_or("a text box").to_string()
    }
}

/// a covered text box (slice-edges.ts Collision)
#[derive(Clone, Debug, PartialEq)]
pub struct Collision {
    /// the covered box: slice index + dialog index
    pub slice: usize,
    pub dialog: usize,
    /// the covering box (a later slice's)
    pub by_slice: usize,
    pub by_label: String,
}

/// the slices' extents along the axis (slice-edges.ts `extents`): start + length per slice, in % of the cross size
fn extents(slices: &[Json], axis: GroupAxis) -> Vec<(f64, f64)> {
    let mut at = 0.0;
    slices
        .iter()
        .map(|s| {
            let w = num(s.get("width").unwrap_or(&Json::Null)).filter(|w| *w > 0.0).unwrap_or(DEFAULT_SLICE_WIDTH);
            let h = num(s.get("height").unwrap_or(&Json::Null)).filter(|h| *h > 0.0).unwrap_or(DEFAULT_SLICE_HEIGHT);
            let length = if axis == GroupAxis::Vertical { (h / w) * 100.0 } else { (w / h) * 100.0 };
            let out = (at, length);
            at += length;
            out
        })
        .collect()
}

/**
 * `dialogCollisions` (slice-edges.ts): text boxes of the group that lie under a later slice's text box (both with a
 * known height) – the later slice's plane paints on top, so the earlier box is covered where they overlap.
 */
pub fn dialog_collisions(group: &Json) -> Vec<Collision> {
    let Some(slices) = group.get("slices").and_then(Json::as_array) else { return Vec::new() };
    let axis = group_axis(group);
    let ext = extents(slices, axis);
    struct GroupBox {
        slice: usize,
        dialog: usize,
        label: String,
        a0: f64,
        a1: f64,
        b0: f64,
        b1: f64,
    }
    let mut boxes: Vec<GroupBox> = Vec::new();
    for (si, s) in slices.iter().enumerate() {
        for (di, d) in s.get("dialog").and_then(Json::as_array).unwrap_or(&[]).iter().enumerate() {
            let Some(b) = dialog_box(d) else { continue };
            let Some(height) = b.height else { continue };
            let (start, len) = ext[si];
            // along the axis: vertical = y (in % of the width: × length / 100), strip = x (in % of the height)
            let (along0, along1, across0, across1) = if axis == GroupAxis::Vertical {
                let a0 = start + (b.top / 100.0) * len;
                (a0, a0 + (height / 100.0) * len, b.left, b.left + b.width)
            } else {
                let a0 = start + (b.left / 100.0) * len;
                (a0, a0 + (b.width / 100.0) * len, b.top, b.top + height)
            };
            boxes.push(GroupBox { slice: si, dialog: di, label: first_words(d), a0: along0, a1: along1, b0: across0, b1: across1 });
        }
    }
    let mut out = Vec::new();
    for x in &boxes {
        for y in &boxes {
            if y.slice <= x.slice {
                continue;
            }
            let overlap = x.a1.min(y.a1) - x.a0.max(y.a0) > 0.5 && x.b1.min(y.b1) - x.b0.max(y.b0) > 0.5;
            if overlap {
                out.push(Collision { slice: x.slice, dialog: x.dialog, by_slice: y.slice, by_label: y.label.clone() });
            }
        }
    }
    out
}
