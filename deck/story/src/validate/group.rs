//! The slice / dialog / event / group check family of the validator (@scutoons/content validate.ts `checkSlice` →
//! `checkDialog` → `checkEvent` → `checkGroup` and their direct sub-checks, #1169): a chapter's webtoon scenes as the
//! creator stores them. Composes the ported leaves: anchor / dialog-fit / dialog-tail / frame / media-quality /
//! characters / recurrence / respawn / slice-edges / stuck (+ collage for pieces and gradients).
//!
//! The collector is a `Vec<Problem>`; messages are verbatim. `CheckCtx` is the data-ified `ValidateContext` subset this
//! family reads (ctx.targets' functions are precomputed maps – a missing key = unknown, never checked).
//!
//! Expression shape checks live here; document orchestration adds positional analyser diagnostics.

use super::anchor::{anchored_rect, is_anchor, PercentBox, ANCHORS};
use super::characters::{legacy_character_id, resolve_character_id, REGULAR_PERSONA};
use super::collage::{collage_problems, gradient_problems, CollageHost};
use super::dialog_fit::{dialog_fit, is_dialog_fit, DIALOG_FITS};
use super::dialog_tail::{is_free_tail, TAIL_KINDS, TAIL_SIDES};
use super::frame::{frame_slice_size, is_frame_ratio_allowed, parse_frame_ratio};
use super::media_quality::is_media_quality;
use super::recurrence::{repeat_of, repeat_problem, RepeatMode};
use super::respawn::{placement_respawn_problem, CatalogRule};
use super::slice_edges::{
    crossed_edges, dialog_box, dialog_collisions, edge_reason, rect_box, slice_edges,
};
use super::stuck::{stuck_message, stuck_points};
use super::{is_event_id, is_int, js_display, js_trim, num, to_number, truthy, Problem};
use crate::json::{Json, Seg};
use crate::reach::{is_written_variable, written_name, ToonFacts};
use std::collections::{HashMap, HashSet};

/// the event types (validate.ts EVENT_TYPES)
pub(super) const EVENT_TYPES: [&str; 18] = [
    "showMessage",
    "showChoices",
    "addChoice",
    "joinScene",
    "leaveScene",
    "hideMessage",
    "showTextBox",
    "fx",
    "unlockLocation",
    "migrate",
    "setAvatarLocation",
    "jumpTo",
    "label",
    "divert",
    "setVariable",
    "giveItem",
    "takeItem",
    "askText",
];
const CONDITION_OPS: [&str; 8] = ["==", "!=", "<", "<=", ">", ">=", "set", "unset"];
/// a joinScene / leaveScene character's view (validate.ts CHARACTER_VARIANTS)
const CHARACTER_VARIANTS: [&str; 3] = ["avatar", "full", "portrait"];
/// the text box kinds (content.ts DIALOG_VARIANTS)
const DIALOG_VARIANTS: [&str; 4] = ["bubble", "caption", "narration", "lyrics"];
/// the fixed tail names (content.ts DIALOG_TAILS)
const DIALOG_TAILS: [&str; 7] = [
    "bottom-left",
    "bottom",
    "bottom-right",
    "top-left",
    "top",
    "top-right",
    "none",
];
/// the box outlines (content.ts DIALOG_SHAPES)
const DIALOG_SHAPES: [&str; 3] = ["box", "wobbly", "oval"];
/// a placed item's action (content.ts SLICE_ITEM_ACTIONS)
const SLICE_ITEM_ACTIONS: [&str; 3] = ["none", "pickup", "events"];
/// a video viewport's / frame's fit (content.ts VIEWPORT_FITS)
const VIEWPORT_FITS: [&str; 4] = ["contain", "width", "height", "cover"];
/// the standard slice's px (content.ts DEFAULT_SLICE – slice_edges.rs's own constants stay the geometry's)
const DEFAULT_SLICE_WIDTH: f64 = 390.0;
/// trigger types (enums.ts Trigger)
const TRIGGERS: [&str; 3] = ["intersect", "hover", "click"];
/// trigger modes (enums.ts TriggerMode)
const TRIGGER_MODES: [&str; 2] = ["mono", "poly"];
/// jump target types (enums.ts JumpToTargetType)
const JUMP_TARGET_TYPES: [&str; 5] = ["chapter", "season", "toon", "product", "xr"];
/// text box reveal effects (enums.ts TextBoxEffect)
const TEXT_BOX_EFFECTS: [&str; 8] = [
    "none", "shiver", "pulse", "wobble", "pop", "slam", "fade", "typeOn",
];
/// the reader's effect sounds (fx.ts FX_SOUNDS)
const FX_SOUNDS: [&str; 11] = [
    "pling", "whoosh", "thunk", "tick", "pop", "thud", "soft", "key", "zap", "boom", "hum",
];
/// the `fx` event's impacts (fx.ts FX_IMPACTS)
const FX_IMPACTS: [&str; 4] = ["shake", "flash", "punch", "vignette"];
/// the longest an impact may play, ms (fx.ts FX_MAX_DURATION)
const FX_MAX_DURATION: f64 = 3000.0;
/// the widest window a portrait phone gives the endless band (validate.ts ENDLESS_PHONE_WINDOW)
const ENDLESS_PHONE_WINDOW: f64 = 0.62;
/// an askText's scopes / lengths (visual-novel.ts)
const ASK_TEXT_SCOPES: [&str; 2] = ["toon", "reader"];
const ASK_TEXT_MAX_LENGTH: i64 = 24;
const ASK_TEXT_LIMIT: i64 = 200;
/// the most pieces one give may hand out (visual-novel.ts GIVE_ITEM_MAX)
const GIVE_ITEM_MAX: i64 = 10;
/// the old boolean `once` (validate.ts ONCE_GONE)
const ONCE_GONE: &str = "once is replaced by repeat ({ mode: \"view\" } = once per page view) – stored documents: run the migration 2026-10-06-repeat";
/// a variable's spelling (validate.ts VARIABLE_FORM)
const VARIABLE_FORM: &str = "a variable is a name of letters, digits and _ (not starting with a digit) – this toon's; global.name for every toon, <toon>.name for another toon's (never reader. / inventory. / … – that is what the reader has, not a variable)";

/// `isFxSoundChoice` (fx.ts): `none` or one of the reader's synthesized sounds
fn is_fx_sound_choice(v: &Json) -> bool {
    v.as_str() == Some("none") || v.as_str().is_some_and(|s| FX_SOUNDS.contains(&s))
}

/// a storyboard shot id (`sb-25-4`, validate.ts SHOT_ID)
fn is_shot_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && (b[0].is_ascii_lowercase() || b[0].is_ascii_digit())
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'_' || *c == b'-')
}

/// a group id (group-ids.ts GROUP_ID_PATTERN): letters, digits, - and _, starting with a letter or digit
fn is_group_id(s: &str) -> bool {
    let b = s.as_bytes();
    !b.is_empty()
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}

/// a divert point's name shape (`/^[a-z0-9_-]+$/i`)
fn is_point_name(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// a video path ends in .mp4 / .webm (`/\.(mp4|webm)$/i`)
fn is_video_path(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    lower.ends_with(".mp4") || lower.ends_with(".webm")
}

fn is_obj(v: Option<&Json>) -> bool {
    v.is_some_and(Json::is_object)
}

fn is_str(v: Option<&Json>) -> bool {
    v.and_then(Json::as_str).is_some()
}

/// `isStr(v) && v` – a non-empty string
fn nonempty_str(v: Option<&Json>) -> Option<&str> {
    v.and_then(Json::as_str).filter(|s| !s.is_empty())
}

fn err(out: &mut Vec<Problem>, path: Vec<Seg>, message: impl Into<String>) {
    out.push(Problem::new("error", path, message.into()));
}
fn warn(out: &mut Vec<Problem>, path: Vec<Seg>, message: impl Into<String>) {
    out.push(Problem::new("warning", path, message.into()));
}
fn info(out: &mut Vec<Problem>, path: Vec<Seg>, message: impl Into<String>) {
    out.push(Problem::new("info", path, message.into()));
}

/// `path` + segments (the `[...path, key]` of the TS)
fn sub(path: &[Seg], extra: &[&str]) -> Vec<Seg> {
    let mut p = path.to_vec();
    p.extend(extra.iter().map(|s| Seg::from(*s)));
    p
}

/// `path` + one index
fn at(path: &[Seg], i: usize) -> Vec<Seg> {
    let mut p = path.to_vec();
    p.push(Seg::Index(i));
    p
}

/// the last segment as the message words it (`path.at(-1)`)
fn last_seg(path: &[Seg]) -> String {
    match path.last() {
        Some(Seg::Key(k)) => k.clone(),
        Some(Seg::Index(i)) => i.to_string(),
        None => "undefined".to_string(),
    }
}

/**
 * The places jumps can lead to, as far as the caller knows them (validate.ts JumpTargets, data-ified: the functions
 * become precomputed maps, a missing entry = not known – the owner decided this for #1169).
 */
#[derive(Clone, Debug, Default)]
pub struct JumpTargets {
    /// the toon of the document being checked (a chapter target without `toon` leads here)
    pub toon: String,
    /// every toon id; None = not known
    pub toons: Option<Vec<String>>,
    /// a toon's chapter numbers; a missing toon key = unknown (no check)
    pub chapters: HashMap<String, Vec<f64>>,
    /// a chapter's group ids keyed `"{toon}/{number}"` (the chapter `Number(target.value)`); a missing key = unknown
    pub labels: HashMap<String, Vec<String>>,
}

/**
 * What the checks know beyond the document (validate.ts ValidateContext, the subset the group family reads; `facts`
 * feeds the expr diagnostics' `knownNames`).
 */
#[derive(Clone, Copy, Default)]
pub struct CheckCtx<'a> {
    /// chapter audio config (for slice music/sample ids)
    pub audio: Option<&'a Json>,
    /// character names of the legacy characters.json (when the toon has no cast in the store)
    pub characters: Option<&'a [String]>,
    /// the season's cast: character id → persona ids (`castIndex` in characters.ts)
    pub cast: Option<&'a Json>,
    /// the registry: character id → persona → { defaultLook, looks: look → moods with a portrait } (`expressionIndex`)
    pub expressions: Option<&'a Json>,
    /// the mood vocabulary's ids
    pub moods: Option<&'a [String]>,
    /// the custom collage presets (`colorations`.presets, COLLAGE.md §12)
    pub presets: Option<&'a Json>,
    /// the item catalog's ids (none = no check)
    pub items: Option<&'a [String]>,
    /// the world map's place ids (unlockLocation events; none = no check)
    pub places: Option<&'a [String]>,
    /// of those, the places that list this toon in their `toons`
    pub toon_places: Option<&'a [String]>,
    /// the world map's region ids (migrate events; none = no check)
    pub regions: Option<&'a [String]>,
    /// the catalog items' variant ids (item id → variant ids)
    pub item_variants: Option<&'a Json>,
    /// the catalog's respawn rules by item id (null = never reappears)
    pub item_respawn: Option<&'a Json>,
    /// what the whole toon says (`toonFacts`; read by the expr diagnostics' `knownNames`)
    pub facts: Option<&'a ToonFacts>,
    /// jump targets the caller knows (checkTargetPlace; none: not checked)
    pub targets: Option<&'a JumpTargets>,
}

// ── the shared small checks (checkRect / checkAnchor / checkLayer / checkScale / checkTail / checkPaint) ─────────

/// `checkRect` (validate.ts): the { x, y, width, height? } of a box in % of the slice; `anchor` places its corner
fn check_rect(
    out: &mut Vec<Problem>,
    rect: Option<&Json>,
    path: &[Seg],
    height_required: bool,
    anchor: Option<&Json>,
    width_optional: bool,
) {
    let Some(rect) = rect.filter(|r| r.is_object()) else {
        err(out, path.to_vec(), "rect is missing");
        return;
    };
    for key in ["x", "y", "width"] {
        if key == "width" && width_optional && rect.get("width").is_none() {
            continue;
        }
        if num(rect.get(key).unwrap_or(&Json::Null)).is_none() {
            err(
                out,
                sub(path, &[key]),
                format!("rect.{key} must be a number (% of the slice)"),
            );
        }
    }
    let height = rect.get("height");
    if if height_required {
        num(height.unwrap_or(&Json::Null)).is_none()
    } else {
        height.is_some() && num(height.unwrap()).is_none()
    } {
        err(
            out,
            sub(path, &["height"]),
            "rect.height must be a number (% of the slice)",
        );
    }
    if num(rect.get("width").unwrap_or(&Json::Null)).is_some_and(|w| w <= 0.0) {
        err(out, sub(path, &["width"]), "rect.width must be > 0");
    }
    if num(height.unwrap_or(&Json::Null)).is_some_and(|h| h <= 0.0) {
        err(out, sub(path, &["height"]), "rect.height must be > 0");
    }
    // the box's drawn corner (anchor.ts: x / y place the anchor point)
    let box_ = match (
        num(rect.get("x").unwrap_or(&Json::Null)),
        num(rect.get("y").unwrap_or(&Json::Null)),
        num(rect.get("width").unwrap_or(&Json::Null)),
    ) {
        (Some(x), Some(y), Some(width)) => Some(anchored_rect(
            &PercentBox {
                x,
                y,
                width,
                height: num(height.unwrap_or(&Json::Null)),
            },
            anchor.unwrap_or(&Json::Null),
            None,
        )),
        _ => None,
    };
    // crossing an edge is a tool (sliceEdges – checkSliceEdges); this only catches a typo far away
    if box_.is_some_and(|b| b.left < -100.0 || b.left > 200.0) {
        warn(out, sub(path, &["x"]), "rect.x is far outside the slice");
    }
    if box_.is_some_and(|b| b.top < -300.0 || b.top > 300.0) {
        warn(out, sub(path, &["y"]), "rect.y is far outside the slice");
    }
}

/// a text box's / placed item's anchor (checkAnchor)
fn check_anchor(out: &mut Vec<Problem>, anchor: Option<&Json>, path: &[Seg]) {
    if anchor.is_some() && !is_anchor(anchor.unwrap()) {
        err(
            out,
            path.to_vec(),
            format!("anchor must be one of {}", ANCHORS.join(", ")),
        );
    }
}

/// a text box's / placed item's / area's place in the layer stack (checkLayer): a whole number ≥ 0
fn check_layer(out: &mut Vec<Problem>, layer: Option<&Json>, path: &[Seg]) {
    if let Some(layer) = layer {
        if !is_int(layer) || num(layer).is_some_and(|v| v < 0.0) {
            err(
                out,
                path.to_vec(),
                "layer must be a whole number ≥ 0 (higher = on top)",
            );
        }
    }
}

fn check_scale(out: &mut Vec<Problem>, scale: Option<&Json>, path: &[Seg]) {
    let Some(scale) = scale else { return };
    match num(scale) {
        Some(v) if v > 0.0 => {
            if !(0.1..=10.0).contains(&v) {
                warn(out, path.to_vec(), "scale is outside 0.1 … 10");
            }
        }
        _ => err(
            out,
            path.to_vec(),
            "scale must be a positive number (1 = original size)",
        ),
    }
}

/// a drawn bubble's tail (checkTail): an older fixed one (a name) or a free one (dialog-tail.ts)
fn check_tail(out: &mut Vec<Problem>, tail: &Json, path: &[Seg]) {
    if let Some(s) = tail.as_str() {
        if !DIALOG_TAILS.contains(&s) {
            err(
                out,
                path.to_vec(),
                format!(
                    "tail must be one of {} or {{ kind, tip, base }}",
                    DIALOG_TAILS.join(", ")
                ),
            );
        }
        return;
    }
    if !is_free_tail(tail) {
        err(out, path.to_vec(), format!("tail must be {{ kind: {}, tip: {{ x, y }} (% of the slice), base: {{ side: {}, at: 0 … 1 }} }}", TAIL_KINDS.join(" | "), TAIL_SIDES.join(" | ")));
        return;
    }
    let at_ = tail
        .get("base")
        .and_then(|b| b.get("at"))
        .and_then(|v| v.as_f64());
    if at_.is_some_and(|a| !(0.0..=1.0).contains(&a)) {
        err(
            out,
            sub(path, &["base", "at"]),
            "base.at must be between 0 and 1 (along the side)",
        );
    }
    let tip = tail.get("tip");
    let far = |key: &str| {
        tip.and_then(|t| t.get(key))
            .and_then(|v| v.as_f64())
            .is_some_and(|v| v.abs() > 1000.0)
    };
    if far("x") || far("y") {
        warn(
            out,
            sub(path, &["tip"]),
            "the tail tip lies very far off the slice (more than 1000 %)",
        );
    }
}

/// a text's fill or outline (checkPaint): a CSS colour or a linear / radial gradient (issue #94)
fn check_paint(out: &mut Vec<Problem>, v: Option<&Json>, path: &[Seg]) {
    let Some(v) = v else { return };
    if v.as_str().is_some() {
        return;
    }
    let t = v.get("type").and_then(Json::as_str);
    if !v.is_object() || !matches!(t, Some("linear") | Some("radial")) {
        err(
            out,
            path.to_vec(),
            format!(
                "{} must be a CSS colour or a gradient {{ type: 'linear' | 'radial', … }}",
                last_seg(path)
            ),
        );
        return;
    }
    if t == Some("linear") && num(v.get("angle").unwrap_or(&Json::Null)).is_none() {
        err(
            out,
            sub(path, &["angle"]),
            "a linear gradient needs an angle (CSS degrees)",
        );
    }
    if t == Some("radial") {
        let center = v.get("center");
        if !is_obj(center)
            || num(center.unwrap().get("x").unwrap_or(&Json::Null)).is_none()
            || num(center.unwrap().get("y").unwrap_or(&Json::Null)).is_none()
        {
            err(
                out,
                sub(path, &["center"]),
                "a radial gradient needs a center { x, y } in % of the box",
            );
        }
        if num(v.get("radius").unwrap_or(&Json::Null)).is_none_or(|r| r <= 0.0) {
            err(
                out,
                sub(path, &["radius"]),
                "radius must be a number > 0 (% of the box)",
            );
        }
    }
    // gradientProblems(v, path, …) – levels pass through verbatim
    out.extend(gradient_problems(v, path));
}

// ── checkDialog ───────────────────────────────────────────────────────────────────────────────────────────────

/// `checkDialog` (validate.ts): one text box of a slice
pub fn check_dialog(d: &Json, path: &[Seg]) -> Vec<Problem> {
    let mut out = Vec::new();
    if !d.is_object() {
        err(&mut out, path.to_vec(), "dialog entry must be an object");
        return out;
    }
    // auto width (dialog-fit.ts): rect.width is an optional max width
    let fit = if is_obj(d.get("rect")) {
        dialog_fit(d)
    } else {
        "height"
    };
    check_rect(
        &mut out,
        d.get("rect"),
        &sub(path, &["rect"]),
        false,
        d.get("anchor"),
        fit == "width",
    );
    check_anchor(&mut out, d.get("anchor"), &sub(path, &["anchor"]));
    if let Some(fit_v) = d.get("fit") {
        if !is_dialog_fit(fit_v) {
            err(
                &mut out,
                sub(path, &["fit"]),
                format!("fit must be one of {}", DIALOG_FITS.join(", ")),
            );
        }
    }
    if d.get("fit").and_then(Json::as_str) == Some("fixed")
        && is_obj(d.get("rect"))
        && num(d.get("rect").unwrap().get("height").unwrap_or(&Json::Null)).is_none()
    {
        err(
            &mut out,
            sub(path, &["rect", "height"]),
            "fit fixed needs rect.height",
        );
    }
    if d.get("fit").and_then(Json::as_str) == Some("height")
        && is_obj(d.get("rect"))
        && d.get("rect").unwrap().get("height").is_some()
    {
        info(
            &mut out,
            sub(path, &["rect", "height"]),
            "rect.height is not used with fit height (the box grows with its text)",
        );
    }
    let text = d.get("text");
    let text_ok = text.and_then(Json::as_str).is_some()
        || text
            .and_then(Json::as_array)
            .is_some_and(|items| items.iter().all(|v| v.as_str().is_some()));
    if !text_ok {
        err(
            &mut out,
            sub(path, &["text"]),
            "text must be a string or string[]",
        );
    }
    if let Some(id) = d.get("id") {
        if id.as_str().is_none() {
            err(&mut out, sub(path, &["id"]), "id must be a string");
        }
    }
    if let Some(v) = d.get("variant") {
        if !v.as_str().is_some_and(|s| DIALOG_VARIANTS.contains(&s)) {
            err(
                &mut out,
                sub(path, &["variant"]),
                format!("variant must be one of {}", DIALOG_VARIANTS.join(", ")),
            );
        }
    }
    if let Some(v) = d.get("frame") {
        if !matches!(v, Json::Bool(_)) {
            err(&mut out, sub(path, &["frame"]), "frame must be true/false");
        }
    }
    if let Some(v) = d.get("size") {
        if !num(v).is_some_and(|s| s > 0.0) {
            err(
                &mut out,
                sub(path, &["size"]),
                "size must be a positive number (% of slice width)",
            );
        }
    }
    if let Some(v) = d.get("align") {
        if !v
            .as_str()
            .is_some_and(|s| ["left", "center", "right"].contains(&s))
        {
            err(
                &mut out,
                sub(path, &["align"]),
                "align must be left, center or right",
            );
        }
    }
    if let Some(v) = d.get("valign") {
        if !v
            .as_str()
            .is_some_and(|s| ["top", "middle", "bottom"].contains(&s))
        {
            err(
                &mut out,
                sub(path, &["valign"]),
                "valign must be top, middle or bottom",
            );
        }
        if v.as_str() != Some("middle") && d.get("rect").and_then(|r| r.get("height")).is_none() {
            warn(
                &mut out,
                sub(path, &["valign"]),
                "valign only works with rect.height",
            );
        }
    }
    if let Some(v) = d.get("font") {
        if !v
            .as_str()
            .is_some_and(|s| ["lettering", "mono"].contains(&s))
        {
            err(
                &mut out,
                sub(path, &["font"]),
                "font must be lettering or mono",
            );
        }
    }
    if let Some(v) = d.get("weight") {
        if num(v) != Some(400.0) && num(v) != Some(700.0) {
            err(
                &mut out,
                sub(path, &["weight"]),
                "weight must be 400 or 700",
            );
        }
    }
    if let Some(v) = d.get("uppercase") {
        if !matches!(v, Json::Bool(_)) {
            err(
                &mut out,
                sub(path, &["uppercase"]),
                "uppercase must be true/false",
            );
        }
    }
    for key in ["color", "stroke"] {
        check_paint(&mut out, d.get(key), &sub(path, &[key]));
    }
    if let Some(v) = d.get("strokeWidth") {
        if !num(v).is_some_and(|w| w >= 0.0) {
            err(
                &mut out,
                sub(path, &["strokeWidth"]),
                "strokeWidth must be a number ≥ 0 (em)",
            );
        }
    }
    if let Some(v) = d.get("letterSpacing") {
        if !num(v).is_some_and(|s| (-0.5..=2.0).contains(&s)) {
            err(
                &mut out,
                sub(path, &["letterSpacing"]),
                "letterSpacing must be a number of em between -0.5 and 2",
            );
        }
    }
    if let Some(v) = d.get("lineHeight") {
        if !num(v).is_some_and(|h| (0.5..=3.0).contains(&h)) {
            err(
                &mut out,
                sub(path, &["lineHeight"]),
                "lineHeight must be a number between 0.5 and 3 (× the font size)",
            );
        }
    }
    if let Some(tail) = d.get("tail") {
        check_tail(&mut out, tail, &sub(path, &["tail"]));
    }
    if let Some(v) = d.get("shape") {
        if !v.as_str().is_some_and(|s| DIALOG_SHAPES.contains(&s)) {
            err(
                &mut out,
                sub(path, &["shape"]),
                format!("shape must be one of {}", DIALOG_SHAPES.join(", ")),
            );
        }
        if v.as_str() == Some("oval") {
            info(&mut out, sub(path, &["shape"]), "oval is drawn as a box now (speech bubbles are rectangles with a tail) – set box or leave it out");
        }
        let drawn_bubble = d.get("variant").and_then(Json::as_str).unwrap_or("bubble") == "bubble"
            && d.get("frame") == Some(&Json::Bool(true));
        if !drawn_bubble {
            info(
                &mut out,
                sub(path, &["shape"]),
                "shape only shows on a drawn bubble (variant bubble, frame true)",
            );
        }
    }
    if let Some(v) = d.get("rotation") {
        if num(v).is_none() {
            err(
                &mut out,
                sub(path, &["rotation"]),
                "rotation must be a number (degrees)",
            );
        }
    }
    check_scale(&mut out, d.get("scale"), &sub(path, &["scale"]));
    check_layer(&mut out, d.get("layer"), &sub(path, &["layer"]));
    if let Some(v) = d.get("mask") {
        if v != &Json::Bool(true) && v.as_str().is_none() {
            err(
                &mut out,
                sub(path, &["mask"]),
                "mask must be true or a CSS color",
            );
        }
    }
    if let Some(v) = d.get("maskShape") {
        if !v.as_str().is_some_and(|s| ["rect", "ellipse"].contains(&s)) {
            err(
                &mut out,
                sub(path, &["maskShape"]),
                "maskShape must be rect or ellipse",
            );
        }
    }
    if let Some(v) = d.get("pad") {
        if num(v).is_none() {
            err(&mut out, sub(path, &["pad"]), "pad must be a number");
        }
    }
    if d.get("tail").is_some() {
        let drawn_bubble = d.get("variant").and_then(Json::as_str).unwrap_or("bubble") == "bubble"
            && d.get("frame") == Some(&Json::Bool(true));
        if !drawn_bubble {
            info(
                &mut out,
                sub(path, &["tail"]),
                "tail only shows on a drawn bubble (variant bubble, frame true)",
            );
        }
    }
    out
}

// ── the script pieces (checkTrigger / checkTarget / checkGive / checkVariant / checkTake / checkItemNamed) ──────

/// a rule the reader decides from its save game, by the event's id (validate.ts needsIds)
fn needs_ids(rule: Option<&Json>) -> bool {
    matches!(
        repeat_of(rule).mode,
        RepeatMode::Once | RepeatMode::Interval
    )
}

/// `repeatWords` (validate.ts): how the message names the rule
fn repeat_words(rule: Option<&Json>) -> String {
    let r = repeat_of(rule);
    match r.mode {
        RepeatMode::Once => "once for good".to_string(),
        RepeatMode::Interval => format!(
            "every {}",
            r.every
                .as_ref()
                .map(Json::to_string)
                .unwrap_or_else(|| "undefined".to_string())
        ),
        _ => r.mode.as_str().to_string(),
    }
}

/// `checkTrigger` (validate.ts): a slice event's / sample's trigger (`sample` = a sound area, `has_id` = the holder
/// carries an event id the save game can remember)
fn check_trigger(
    out: &mut Vec<Problem>,
    trigger: Option<&Json>,
    path: &[Seg],
    sample: bool,
    has_id: bool,
) {
    let Some(trigger) = trigger.filter(|t| t.is_object()) else {
        if !sample {
            err(out, path.to_vec(), "trigger is missing");
        }
        return;
    };
    if !trigger
        .get("type")
        .and_then(Json::as_str)
        .is_some_and(|t| TRIGGERS.contains(&t))
    {
        err(
            out,
            sub(path, &["type"]),
            format!("trigger.type must be one of {}", TRIGGERS.join(", ")),
        );
    }
    if let Some(mode) = trigger.get("mode") {
        if !mode.as_str().is_some_and(|m| TRIGGER_MODES.contains(&m)) {
            err(
                out,
                sub(path, &["mode"]),
                "trigger.mode must be mono or poly",
            );
        }
    }
    if trigger.get("once").is_some() {
        err(out, sub(path, &["once"]), ONCE_GONE);
    }
    if let Some(repeat) = trigger.get("repeat") {
        if let Some(problem) = repeat_problem(Some(repeat)) {
            err(out, sub(path, &["repeat"]), problem);
        } else if needs_ids(Some(repeat)) && !sample && !has_id {
            err(out, sub(path, &["repeat"]), format!("\"{}\" needs the event's id (the reader's save game remembers it) – the creator assigns it", repeat_words(Some(repeat))));
        }
    }
    let t = trigger.get("type").and_then(Json::as_str);
    if ((t == Some("click") || t == Some("hover")) && sample) || trigger.get("rect").is_some() {
        check_rect(
            out,
            trigger.get("rect"),
            &sub(path, &["rect"]),
            true,
            None,
            false,
        );
    }
}

/// `checkTarget` (validate.ts): where a jump leads { type, value, toon?, label?, anyOf? }
fn check_target(out: &mut Vec<Problem>, target: Option<&Json>, path: &[Seg], ctx: &CheckCtx) {
    let Some(target) = target.filter(|t| t.is_object()) else {
        err(out, path.to_vec(), "target is missing");
        return;
    };
    if !target
        .get("type")
        .and_then(Json::as_str)
        .is_some_and(|t| JUMP_TARGET_TYPES.contains(&t))
    {
        err(
            out,
            sub(path, &["type"]),
            format!(
                "target.type must be one of {}",
                JUMP_TARGET_TYPES.join(", ")
            ),
        );
    }
    if target.get("value").is_none() || target.get("value").and_then(Json::as_str) == Some("") {
        err(out, sub(path, &["value"]), "target.value is missing");
    }
    if let Some(any_of) = target.get("anyOf") {
        let bad = !any_of
            .as_array()
            .is_some_and(|l| !l.is_empty() && l.iter().all(|v| nonempty_str(Some(v)).is_some()));
        if bad {
            err(
                out,
                sub(path, &["anyOf"]),
                "anyOf must be a list of group ids (one of them is picked at random)",
            );
        }
    }
    if let Some(toon) = target.get("toon") {
        if target.get("type").and_then(Json::as_str) != Some("chapter") {
            err(out, sub(path, &["toon"]), "toon belongs to a chapter target (a chapter of another toon) – a toon page is type \"toon\"");
        } else if nonempty_str(Some(toon)).is_none() {
            err(
                out,
                sub(path, &["toon"]),
                "toon must be a toon id (absent = this toon)",
            );
        }
    }
    check_target_place(out, target, path, ctx.targets);
}

/// `checkTargetPlace` (validate.ts): does the place a jump leads to exist – where the caller can tell (ctx.targets).
/// A place known not to exist is an ERROR; another toon's unloaded groups warn that they can't be checked.
fn check_target_place(
    out: &mut Vec<Problem>,
    target: &Json,
    path: &[Seg],
    known: Option<&JumpTargets>,
) {
    let Some(known) = known else { return };
    if let (Some("toon"), Some(value), Some(toons)) = (
        target.get("type").and_then(Json::as_str),
        target.get("value").and_then(Json::as_str),
        known.toons.as_ref(),
    ) {
        if !toons.iter().any(|t| t == value) {
            err(
                out,
                sub(path, &["value"]),
                format!("there is no toon \"{value}\""),
            );
            return;
        }
    }
    if target.get("type").and_then(Json::as_str) != Some("chapter")
        || target.get("value").is_none()
        || target.get("value").and_then(Json::as_str) == Some("")
    {
        return;
    }
    let other_toon = nonempty_str(target.get("toon")).filter(|t| *t != known.toon);
    let toon: &str = other_toon.unwrap_or(&known.toon);
    let other = other_toon.is_some();
    if other && known.toons.is_some() && !known.toons.as_ref().unwrap().iter().any(|t| t == toon) {
        err(
            out,
            sub(path, &["toon"]),
            format!("there is no toon \"{toon}\""),
        );
        return;
    }
    let number = super::to_number(target.get("value").unwrap_or(&Json::Null));
    let value_text = js_display(target.get("value"));
    let where_ = if other {
        format!("{toon} chapter {value_text}")
    } else {
        format!("chapter {value_text}")
    };
    if let Some(chapters) = known.chapters.get(toon) {
        if !chapters.contains(&number) {
            err(
                out,
                sub(path, &["value"]),
                format!(
                    "{} has no chapter {value_text}",
                    if other {
                        toon.to_string()
                    } else {
                        "the toon".to_string()
                    }
                ),
            );
            return;
        }
    }
    let mut wanted: Vec<&str> = Vec::new();
    if let Some(l) = nonempty_str(target.get("label")) {
        wanted.push(l);
    }
    if let Some(any_of) = target.get("anyOf").and_then(Json::as_array) {
        wanted.extend(any_of.iter().filter_map(|l| nonempty_str(Some(l))));
    }
    if wanted.is_empty() {
        return;
    }
    let labels = known.labels.get(&format!("{toon}/{number}"));
    let field = if nonempty_str(target.get("label")).is_some() {
        "label"
    } else {
        "anyOf"
    };
    let Some(labels) = labels else {
        if other {
            warn(out, sub(path, &[field]), format!("can't check {where_}: its groups aren't loaded (no access to {toon}?) – make sure {} exist there", wanted.iter().map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(", ")));
        }
        return;
    };
    for l in wanted {
        if !labels.iter().any(|x| x == l) {
            err(
                out,
                sub(path, &[field]),
                format!("{where_} has no group \"{l}\""),
            );
        }
    }
}

/// `checkGive` (validate.ts): what a script gives – a catalog item, 1 … GIVE_ITEM_MAX pieces
fn check_give(out: &mut Vec<Problem>, p: Option<&Json>, path: &[Seg], ctx: &CheckCtx, what: &str) {
    let item = p.and_then(|p| p.get("item"));
    if !is_obj(p) || nonempty_str(item).is_none() {
        err(
            out,
            sub(path, &["item"]),
            format!("{what} needs an item from the catalog"),
        );
        return;
    }
    let item_id = item.unwrap().as_str().unwrap();
    if ctx.items.is_some() && !ctx.items.unwrap().iter().any(|i| i == item_id) {
        warn(
            out,
            sub(path, &["item"]),
            format!("\"{item_id}\" is not in the item catalog"),
        );
    }
    if let Some(qty) = p.unwrap().get("qty") {
        if !is_int(qty) || !num(qty).is_some_and(|q| q >= 1.0 && q <= GIVE_ITEM_MAX as f64) {
            err(
                out,
                sub(path, &["qty"]),
                format!("qty is a whole number 1 … {GIVE_ITEM_MAX}"),
            );
        }
    }
    check_variant(
        out,
        item,
        p.unwrap().get("variant"),
        &sub(path, &["variant"]),
        ctx,
    );
}

/// `checkVariant` (validate.ts): a give's / pickup's variant – one of the item's when known
fn check_variant(
    out: &mut Vec<Problem>,
    item: Option<&Json>,
    variant: Option<&Json>,
    path: &[Seg],
    ctx: &CheckCtx,
) {
    let Some(variant) = variant else { return };
    if nonempty_str(Some(variant)).is_none() {
        err(
            out,
            path.to_vec(),
            "variant must be the id of one of the item's variants",
        );
        return;
    }
    let known = item
        .and_then(Json::as_str)
        .and_then(|i| ctx.item_variants.and_then(|m| m.get(i)))
        .map(Json::strings);
    if let Some(known) = known {
        let variant = variant.as_str().unwrap();
        if !known.iter().any(|v| v == variant) {
            let item_text = js_display(item);
            err(
                out,
                path.to_vec(),
                format!(
                    "\"{item_text}\" has no variant \"{variant}\" ({})",
                    if known.is_empty() {
                        "none".to_string()
                    } else {
                        known.join(", ")
                    }
                ),
            );
        }
    }
}

/// `checkTake` (validate.ts): like a give, plus its repeat rule (the trigger intervals)
fn check_take(out: &mut Vec<Problem>, p: Option<&Json>, path: &[Seg], ctx: &CheckCtx, what: &str) {
    check_give(out, p, path, ctx, what);
    if is_obj(p) {
        if let Some(repeat) = p.unwrap().get("repeat") {
            if let Some(problem) = repeat_problem(Some(repeat)) {
                err(out, sub(path, &["repeat"]), problem);
            }
        }
    }
}

/// `checkItemNamed` (validate.ts): a story variable named like a catalog item – an item is never a variable
fn check_item_named(
    out: &mut Vec<Problem>,
    name: Option<&Json>,
    path: &[Seg],
    ctx: &CheckCtx,
    write: bool,
) {
    let Some(plain) = name.and_then(Json::as_str).and_then(written_name) else {
        return;
    };
    let Some(items) = ctx.items else { return };
    if !items.iter().any(|i| i == plain) {
        return;
    }
    let name = name.unwrap().as_str().unwrap();
    warn(
        out,
        path.to_vec(),
        if write {
            format!("\"{name}\" is a catalog item, not a story variable – give it with giveItem (a choice: give); this only counts in the story")
        } else {
            format!("\"{name}\" is a catalog item, not a story variable – what the reader has is inventory.{plain}")
        },
    );
}

/// `checkCondition` (validate.ts): "Only if" on an event – { variable, op, value? } or an expression { expr }
fn check_condition(out: &mut Vec<Problem>, cond: Option<&Json>, path: &[Seg], ctx: &CheckCtx) {
    if is_obj(cond) && cond.unwrap().get("expr").is_some() {
        let cond = cond.unwrap();
        let expr = cond.get("expr").unwrap();
        if expr.as_str().is_none_or(|s| s.trim().is_empty()) {
            err(
                out,
                sub(path, &["expr"]),
                "the condition needs an expression",
            );
            return;
        }
        for (key, _) in cond.entries().unwrap() {
            if key != "expr" {
                err(
                    out,
                    sub(path, &[key]),
                    "an expression condition has only expr",
                );
            }
        }
        let names = ctx.facts.map(|facts| crate::reach::fact_names(facts.toon.as_deref(), facts.variables.iter().map(String::as_str)));
        let options = crate::expr::analyse::AnalyseOptions { known_names: names.as_deref(), known_items: ctx.items, ..Default::default() };
        for diagnostic in crate::expr::analyse::analyse_expression(expr.as_str().unwrap(), &options).errors {
            let mut problem = Problem::new(super::document::expr_level(&diagnostic), sub(path, &["expr"]), format!("the condition: {} – at {}{}", diagnostic.message, diagnostic.start + 1, if diagnostic.end > diagnostic.start + 1 { format!("–{}", diagnostic.end) } else { String::new() }));
            problem.diagnostic = Some(diagnostic);
            out.push(problem);
        }
        return;
    }
    let variable = cond.and_then(|c| c.get("variable"));
    if !is_obj(cond) || nonempty_str(variable).is_none() {
        err(
            out,
            sub(path, &["variable"]),
            "the condition needs a variable",
        );
        return;
    }
    let variable = variable.unwrap().as_str().unwrap();
    if !is_written_variable(variable) && !variable.starts_with("picked:") {
        warn(out, sub(path, &["variable"]), VARIABLE_FORM);
    } else {
        check_item_named(
            out,
            cond.unwrap().get("variable"),
            &sub(path, &["variable"]),
            ctx,
            false,
        );
    }
    let op = cond.unwrap().get("op").and_then(Json::as_str);
    if !op.is_some_and(|o| CONDITION_OPS.contains(&o)) {
        err(
            out,
            sub(path, &["op"]),
            format!(
                "the condition's op must be one of {}",
                CONDITION_OPS.join(" ")
            ),
        );
        return;
    }
    if !matches!(op, Some("set") | Some("unset"))
        && (cond.unwrap().get("value").is_none()
            || cond.unwrap().get("value").and_then(Json::as_str) == Some(""))
    {
        err(
            out,
            sub(path, &["value"]),
            "the condition needs a value to compare with",
        );
    }
}

/// `checkActions` (validate.ts): a choice's action(s) – set / add / jumpTo / divert / give / take, one or a list
fn check_actions(out: &mut Vec<Problem>, on_select: Option<&Json>, path: &[Seg], ctx: &CheckCtx) {
    let Some(on_select) = on_select else { return };
    let list: Vec<&Json> = match on_select {
        Json::Array(items) => items.iter().collect(),
        other => vec![other],
    };
    for (i, a) in list.iter().enumerate() {
        let ap = if matches!(on_select, Json::Array(_)) {
            at(path, i)
        } else {
            path.to_vec()
        };
        if !a.is_object() {
            err(out, ap, "an action must be an object");
            continue;
        }
        if is_obj(a.get("jumpTo")) {
            check_target(
                out,
                a.get("jumpTo").unwrap().get("target"),
                &sub(&ap, &["jumpTo", "target"]),
                ctx,
            );
        } else if is_obj(a.get("divert")) {
            if nonempty_str(a.get("divert").unwrap().get("to")).is_none() {
                err(
                    out,
                    sub(&ap, &["divert", "to"]),
                    "divert needs the name of a point in the script",
                );
            }
        } else if is_obj(a.get("set")) {
            let set = a.get("set").unwrap();
            if nonempty_str(set.get("variable")).is_none() {
                err(out, sub(&ap, &["set", "variable"]), "set needs a variable");
            } else if !is_written_variable(set.get("variable").unwrap().as_str().unwrap()) {
                warn(out, sub(&ap, &["set", "variable"]), VARIABLE_FORM);
            } else {
                check_item_named(
                    out,
                    set.get("variable"),
                    &sub(&ap, &["set", "variable"]),
                    ctx,
                    true,
                );
            }
        } else if is_obj(a.get("add")) {
            let add = a.get("add").unwrap();
            if nonempty_str(add.get("variable")).is_none() {
                err(out, sub(&ap, &["add", "variable"]), "add needs a variable");
            } else if !is_written_variable(add.get("variable").unwrap().as_str().unwrap()) {
                warn(out, sub(&ap, &["add", "variable"]), VARIABLE_FORM);
            } else {
                check_item_named(
                    out,
                    add.get("variable"),
                    &sub(&ap, &["add", "variable"]),
                    ctx,
                    true,
                );
            }
            if num(add.get("value").unwrap_or(&Json::Null)).is_none() {
                err(out, sub(&ap, &["add", "value"]), "add needs a number");
            }
        } else if is_obj(a.get("give")) {
            check_give(out, a.get("give"), &sub(&ap, &["give"]), ctx, "give");
        } else if is_obj(a.get("take")) {
            check_take(out, a.get("take"), &sub(&ap, &["take"]), ctx, "take");
        } else {
            err(
                out,
                ap,
                "an action is set, add, give, take, jumpTo or divert",
            );
        }
    }
}

/// a character reference's fields: its name (or id), persona, look and mood (each may be absent)
#[derive(Clone, Copy)]
struct CharacterRef<'j> {
    name: Option<&'j Json>,
    persona: Option<&'j Json>,
    look: Option<&'j Json>,
    mood: Option<&'j Json>,
}

/**
 * `checkCharacterRef` (validate.ts): character / persona / look / mood of a VN character reference against the
 * season's cast and the registry. `key` is the field the warning is on ("character" / "name").
 */
fn check_character_ref(out: &mut Vec<Problem>, r: CharacterRef, path: &[Seg], ctx: &CheckCtx, key: &str) {
    let CharacterRef { name: r_name, persona: r_persona, look: r_look, mood: r_mood } = r;
    let Some(mut name) = nonempty_str(r_name).map(String::from) else {
        return;
    };
    let persona_field = nonempty_str(r_persona);
    let mut persona = persona_field.unwrap_or(REGULAR_PERSONA).to_string();
    // a former character that is a persona now (plf → catpope · human): resolves, but the ref should be updated
    if ctx.expressions.is_some()
        && legacy_character_id(&name).is_some()
        && ctx.expressions.unwrap().get(&name).is_none()
    {
        let resolved = resolve_character_id(&name, persona_field);
        info(
            out,
            sub(path, &[key]),
            format!(
                "\"{name}\" is an old id – now {} · {}",
                resolved.character, resolved.persona
            ),
        );
        name = resolved.character;
        persona = resolved.persona;
    }
    if let Some(cast) = ctx.cast {
        if cast.get(&name).is_none() {
            let message = if ctx.expressions.is_some_and(|e| e.get(&name).is_some()) {
                format!("character \"{name}\" is not in this season's cast")
            } else {
                format!("unknown character \"{name}\"")
            };
            warn(out, sub(path, &[key]), message);
            return;
        }
    } else if let Some(characters) = ctx.characters {
        if !characters.iter().any(|c| c == &name) {
            warn(
                out,
                sub(path, &[key]),
                format!("unknown character \"{name}\""),
            );
            return;
        }
    }
    let Some(personas) = ctx.expressions.and_then(|e| e.get(&name)) else {
        return;
    };
    let Some(p) = personas.get(&persona) else {
        let all = personas
            .entries()
            .map(|e| {
                e.iter()
                    .map(|(k, _)| k.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        warn(
            out,
            sub(path, &["persona"]),
            format!("{name} has no persona \"{persona}\" ({all})"),
        );
        return;
    };
    if ctx.cast.is_some_and(|c| c.get(&name).is_some()) {
        let in_cast = ctx
            .cast
            .and_then(|c| c.get(&name))
            .and_then(Json::as_array)
            .is_some_and(|list| list.iter().any(|v| v.as_str() == Some(persona.as_str())));
        if !in_cast {
            warn(
                out,
                sub(path, &["persona"]),
                format!("{name} · {persona} is not in this season's cast"),
            );
        }
    }
    let look = nonempty_str(r_look)
        .unwrap_or_else(|| {
            p.get("defaultLook")
                .and_then(Json::as_str)
                .unwrap_or_default()
        })
        .to_string();
    let Some(look_entry) = p.get("looks").and_then(|l| l.get(&look)) else {
        let all = p
            .get("looks")
            .and_then(Json::entries)
            .map(|e| {
                e.iter()
                    .map(|(k, _)| k.clone())
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let who = if persona == REGULAR_PERSONA {
            name.clone()
        } else {
            format!("{name} · {persona}")
        };
        warn(
            out,
            sub(path, &["look"]),
            format!("{who} has no look \"{look}\" ({all}) – the reader shows the default look"),
        );
        return;
    };
    if let Some(mood) = nonempty_str(r_mood) {
        if ctx.moods.is_some() && !ctx.moods.unwrap().iter().any(|m| m == mood) {
            warn(
                out,
                sub(path, &["mood"]),
                format!("mood \"{mood}\" is not in the mood vocabulary – the reader shows neutral"),
            );
        } else {
            let moods: Vec<String> = look_entry.strings();
            if !moods.iter().any(|m| m == mood) {
                warn(
                    out,
                    sub(path, &["mood"]),
                    format!("{name} ({look}) has no \"{mood}\" image – falls back to neutral"),
                );
            }
        }
    }
}

// ── checkEvent ────────────────────────────────────────────────────────────────────────────────────────────────

/**
 * `checkEvent` (validate.ts): one event of a group's script, a slice's tap/hover/show areas (`slice_event` = carries
 * a trigger and a layer) or a placed item's taps.
 */
pub fn check_event(e: &Json, path: &[Seg], ctx: &CheckCtx, slice_event: bool) -> Vec<Problem> {
    let mut out = Vec::new();
    if !e.is_object() {
        err(&mut out, path.to_vec(), "event must be an object");
        return out;
    }
    let ty = e.get("type").and_then(Json::as_str);
    if !ty.is_some_and(|t| EVENT_TYPES.contains(&t)) {
        warn(
            &mut out,
            sub(path, &["type"]),
            format!(
                "unknown event type \"{}\" – the reader skips it",
                js_display(e.get("type"))
            ),
        );
        return out;
    }
    let p = e.get("params");
    let pp = sub(path, &["params"]);
    let p_obj = p.filter(|v| v.is_object());
    match ty.unwrap() {
        "showMessage" => {
            if !is_obj(p) || !is_str(p_obj.unwrap().get("text")) {
                err(
                    &mut out,
                    sub(&pp, &["text"]),
                    "showMessage needs params.text",
                );
            }
            if is_obj(p) && p_obj.unwrap().get("character").is_some_and(truthy) {
                let p = p_obj.unwrap();
                check_character_ref(
                    &mut out,
                    CharacterRef { name: p.get("character"), persona: p.get("persona"), look: None, mood: None },
                    &pp,
                    ctx,
                    "character",
                );
            }
        }
        "addChoice" => {
            if !is_obj(p) || !is_str(p_obj.unwrap().get("label")) {
                err(
                    &mut out,
                    sub(&pp, &["label"]),
                    "addChoice needs params.label",
                );
            }
            if is_obj(p) {
                check_actions(
                    &mut out,
                    p_obj.unwrap().get("onSelect"),
                    &sub(&pp, &["onSelect"]),
                    ctx,
                );
            }
        }
        "label" => {
            if !is_obj(p) || nonempty_str(p_obj.unwrap().get("name")).is_none() {
                err(&mut out, sub(&pp, &["name"]), "a point needs a name");
            } else if !is_point_name(p_obj.unwrap().get("name").unwrap().as_str().unwrap()) {
                warn(
                    &mut out,
                    sub(&pp, &["name"]),
                    "a point name uses letters, digits, - and _",
                );
            }
        }
        "divert" => {
            if !is_obj(p) || nonempty_str(p_obj.unwrap().get("to")).is_none() {
                err(
                    &mut out,
                    sub(&pp, &["to"]),
                    "divert needs the name of a point in the script",
                );
            }
        }
        "setVariable" => {
            if !is_obj(p) || nonempty_str(p_obj.unwrap().get("variable")).is_none() {
                err(
                    &mut out,
                    sub(&pp, &["variable"]),
                    "setVariable needs a variable",
                );
            } else {
                let p = p_obj.unwrap();
                let variable = p.get("variable").unwrap().as_str().unwrap();
                if !is_written_variable(variable) {
                    warn(&mut out, sub(&pp, &["variable"]), VARIABLE_FORM);
                } else {
                    check_item_named(
                        &mut out,
                        p.get("variable"),
                        &sub(&pp, &["variable"]),
                        ctx,
                        true,
                    );
                }
                let op = p.get("op").and_then(Json::as_str);
                if p.get("op").is_some() && op != Some("set") && op != Some("add") {
                    err(&mut out, sub(&pp, &["op"]), "op is set or add");
                }
                if op == Some("add") && num(p.get("value").unwrap_or(&Json::Null)).is_none() {
                    err(&mut out, sub(&pp, &["value"]), "add needs a number");
                }
                if op != Some("add")
                    && (p.get("value").is_none()
                        || p.get("value").and_then(Json::as_str) == Some(""))
                {
                    err(&mut out, sub(&pp, &["value"]), "setVariable needs a value");
                }
            }
        }
        "giveItem" => check_give(&mut out, p, &pp, ctx, "giveItem"),
        "takeItem" => check_take(&mut out, p, &pp, ctx, "takeItem"),
        "unlockLocation" => {
            // a place of the world map (agents/MAP.md §3.1); one that is not on it: the reader does nothing at all
            if !is_obj(p)
                || p_obj
                    .unwrap()
                    .get("location")
                    .and_then(Json::as_str)
                    .is_none_or(|s| s.trim().is_empty())
            {
                err(
                    &mut out,
                    sub(&pp, &["location"]),
                    "unlockLocation needs params.location: a place id of the world map",
                );
            } else {
                let p = p_obj.unwrap();
                let location = p.get("location").and_then(Json::as_str).unwrap_or("");
                if ctx.places.is_some() && !ctx.places.unwrap().iter().any(|x| x == location) {
                    warn(&mut out, sub(&pp, &["location"]), format!("the place \"{location}\" is not on the world map – this event does nothing for the readers"));
                // another toon's place: allowed (owner 2026-10-11) – this toon's map shows it as a plain marker
                } else if ctx.toon_places.is_some()
                    && !ctx.toon_places.unwrap().iter().any(|x| x == location)
                {
                    info(&mut out, sub(&pp, &["location"]), format!("the place \"{location}\" doesn't list this toon – its map shows it as a plain marker (no name, no picture); add the toon to the place's toons"));
                }
                if p.get("silent").is_some() && !matches!(p.get("silent"), Some(Json::Bool(_))) {
                    err(&mut out, sub(&pp, &["silent"]), "silent must be true/false");
                }
                if let Some(map) = p.get("map") {
                    if map.as_str() != Some("open") && map.as_str() != Some("toast") {
                        err(
                            &mut out,
                            sub(&pp, &["map"]),
                            "map must be \"open\" or \"toast\" (or unset: by the trigger)",
                        );
                    }
                }
            }
        }
        "migrate" => {
            // a region of the world map (agents/MAP.md §8.10); the reader (no `who`) or a character moves there
            if !is_obj(p)
                || p_obj
                    .unwrap()
                    .get("region")
                    .and_then(Json::as_str)
                    .is_none_or(|s| s.trim().is_empty())
            {
                err(
                    &mut out,
                    sub(&pp, &["region"]),
                    "migrate needs params.region: a region id of the world map",
                );
            } else {
                let p = p_obj.unwrap();
                let region = p.get("region").and_then(Json::as_str).unwrap_or("");
                if ctx.regions.is_some() && !ctx.regions.unwrap().iter().any(|x| x == region) {
                    warn(&mut out, sub(&pp, &["region"]), format!("the region \"{region}\" is not on the world map – this event does nothing for the readers"));
                }
                // a character id of the registry (any character may move – not only the season's cast)
                if p.get("who").is_some()
                    && p.get("who")
                        .and_then(Json::as_str)
                        .is_none_or(|s| s.trim().is_empty())
                {
                    err(
                        &mut out,
                        sub(&pp, &["who"]),
                        "who must be a character id (or unset: the reader)",
                    );
                }
                if p.get("silent").is_some() && !matches!(p.get("silent"), Some(Json::Bool(_))) {
                    err(&mut out, sub(&pp, &["silent"]), "silent must be true/false");
                }
            }
        }
        "setAvatarLocation" => {
            // the reader's avatar stands at a place of the world map (research/CAVE.md D1)
            if !is_obj(p)
                || p_obj
                    .unwrap()
                    .get("location")
                    .and_then(Json::as_str)
                    .is_none_or(|s| s.trim().is_empty())
            {
                err(
                    &mut out,
                    sub(&pp, &["location"]),
                    "setAvatarLocation needs params.location: a place id of the world map",
                );
            } else {
                let location = p_obj
                    .unwrap()
                    .get("location")
                    .and_then(Json::as_str)
                    .unwrap_or("");
                if ctx.places.is_some() && !ctx.places.unwrap().iter().any(|x| x == location) {
                    warn(&mut out, sub(&pp, &["location"]), format!("the place \"{location}\" is not on the world map – this event does nothing for the readers"));
                }
            }
        }
        "jumpTo" => {
            if !is_obj(p) {
                err(&mut out, pp.clone(), "jumpTo needs params.target");
            } else {
                check_target(
                    &mut out,
                    p_obj.unwrap().get("target"),
                    &sub(&pp, &["target"]),
                    ctx,
                );
            }
        }
        "joinScene" | "leaveScene" => {
            let characters = p_obj
                .and_then(|p| p.get("characters"))
                .and_then(Json::as_array);
            if let Some(characters) = characters.filter(|_| is_obj(p)) {
                for (i, ch) in characters.iter().enumerate() {
                    let cp = at(&sub(&pp, &["characters"]), i); // [...pp, 'characters', i]
                    let id = if ch.is_object() {
                        ch.get("character")
                            .filter(|v| !matches!(v, Json::Null))
                            .or_else(|| ch.get("name"))
                    } else {
                        None
                    };
                    let key = if ch.is_object() && ch.get("character").is_some() {
                        "character"
                    } else {
                        "name"
                    };
                    if nonempty_str(id).is_none() {
                        err(&mut out, sub(&cp, &["character"]), "character is missing");
                    } else {
                        let r = if ty.unwrap() == "joinScene" {
                            CharacterRef { name: id, persona: ch.get("persona"), look: ch.get("look"), mood: ch.get("mood") }
                        } else {
                            CharacterRef { name: id, persona: ch.get("persona"), look: None, mood: None }
                        };
                        check_character_ref(&mut out, r, &cp, ctx, key);
                    }
                    // `ch?.variant ?? ch?.position?.variant`
                    let view = ch
                        .get("variant")
                        .filter(|v| !matches!(v, Json::Null))
                        .or_else(|| ch.get("position").and_then(|pos| pos.get("variant")));
                    if let Some(view) = view {
                        if truthy(view)
                            && !view
                                .as_str()
                                .is_some_and(|v| CHARACTER_VARIANTS.contains(&v))
                        {
                            let field = if ch.get("variant").is_some() {
                                "variant"
                            } else {
                                "position"
                            };
                            err(
                                &mut out,
                                sub(&cp, &[field]),
                                "the view (variant) must be avatar, full or portrait",
                            );
                        }
                    }
                }
            } else {
                err(
                    &mut out,
                    sub(&pp, &["characters"]),
                    format!("{} needs params.characters[]", ty.unwrap()),
                );
            }
        }
        "askText" => {
            if !is_obj(p) || !is_str(p_obj.unwrap().get("text")) {
                err(
                    &mut out,
                    sub(&pp, &["text"]),
                    "askText needs params.text (the question)",
                );
            }
            if let Some(p) = p_obj {
                if p.get("character").is_some_and(truthy) {
                    check_character_ref(
                        &mut out,
                        CharacterRef { name: p.get("character"), persona: p.get("persona"), look: None, mood: None },
                        &pp,
                        ctx,
                        "character",
                    );
                }
                if let Some(scope) = p.get("scope") {
                    if !scope.as_str().is_some_and(|s| ASK_TEXT_SCOPES.contains(&s)) {
                        err(
                            &mut out,
                            sub(&pp, &["scope"]),
                            format!("scope must be {}", ASK_TEXT_SCOPES.join(" or ")),
                        );
                    }
                }
                if p.get("scope").and_then(Json::as_str) != Some("reader") {
                    match nonempty_str(p.get("variable")) {
                        None => err(
                            &mut out,
                            sub(&pp, &["variable"]),
                            "askText needs the variable the answer goes to",
                        ),
                        Some(v) if !is_written_variable(v) => {
                            err(&mut out, sub(&pp, &["variable"]), VARIABLE_FORM)
                        }
                        Some(_) => check_item_named(
                            &mut out,
                            p.get("variable"),
                            &sub(&pp, &["variable"]),
                            ctx,
                            true,
                        ),
                    }
                } else if p.get("variable").is_some() {
                    info(
                        &mut out,
                        sub(&pp, &["variable"]),
                        "the answer is the reader's name (reader.name) – the variable is not used",
                    );
                }
                if let Some(v) = p.get("maxLength") {
                    if !is_int(v) || !num(v).is_some_and(|n| n >= 1.0 && n <= ASK_TEXT_LIMIT as f64)
                    {
                        err(
                            &mut out,
                            sub(&pp, &["maxLength"]),
                            format!("maxLength is a whole number 1 … {ASK_TEXT_LIMIT}"),
                        );
                    }
                }
                for key in ["placeholder", "answer", "default"] {
                    if p.get(key).is_some() && !is_str(p.get(key)) {
                        err(&mut out, sub(&pp, &[key]), format!("{key} must be a text"));
                    }
                }
                // `p.default.trim().length > (p.maxLength ?? ASK_TEXT_MAX_LENGTH)`: nullish falls back; a present
                // value coerces like the JS `>` (ToNumber: "1" → 1, false → 0, a non-numeric → NaN, and `>` against
                // NaN is false). `.length` counts UTF-16 units (encode_utf16, not bytes / chars).
                let max = match p.get("maxLength") {
                    None | Some(Json::Null) => ASK_TEXT_MAX_LENGTH as f64,
                    Some(v) => to_number(v),
                };
                if p.get("default")
                    .and_then(Json::as_str)
                    .is_some_and(|d| js_trim(d).encode_utf16().count() as f64 > max)
                {
                    warn(
                        &mut out,
                        sub(&pp, &["default"]),
                        "the default answer is longer than maxLength",
                    );
                }
            }
        }
        "showTextBox" => {
            // any text box (e.g. an onomatopoeia) this event reveals (owner 2026-10-03)
            if !is_obj(p) || nonempty_str(p_obj.unwrap().get("dialog")).is_none() {
                err(
                    &mut out,
                    sub(&pp, &["dialog"]),
                    "showTextBox needs params.dialog (the id of the text box it reveals)",
                );
            }
            if let Some(p) = p_obj {
                if let Some(v) = p.get("effect") {
                    if !v.as_str().is_some_and(|s| TEXT_BOX_EFFECTS.contains(&s)) {
                        err(
                            &mut out,
                            sub(&pp, &["effect"]),
                            format!("effect must be one of {}", TEXT_BOX_EFFECTS.join(", ")),
                        );
                    }
                }
                if let Some(v) = p.get("duration") {
                    if !num(v).is_some_and(|d| d <= 5000.0) {
                        warn(
                            &mut out,
                            sub(&pp, &["duration"]),
                            "duration is capped at 5000 ms by the reader",
                        );
                    }
                }
                if let Some(v) = p.get("delay") {
                    if !num(v).is_some_and(|d| d <= 5000.0) {
                        warn(
                            &mut out,
                            sub(&pp, &["delay"]),
                            "delay is capped at 5000 ms by the reader",
                        );
                    }
                }
                if let Some(v) = p.get("mode") {
                    if !v.as_str().is_some_and(|m| TRIGGER_MODES.contains(&m)) {
                        err(&mut out, sub(&pp, &["mode"]), "mode must be mono or poly");
                    }
                }
                for key in ["wait", "stay"] {
                    if let Some(v) = p.get(key) {
                        if !matches!(v, Json::Bool(_)) {
                            err(
                                &mut out,
                                sub(&pp, &[key]),
                                format!("{key} must be true/false"),
                            );
                        }
                    }
                }
                if let Some(v) = p.get("sound") {
                    if !is_fx_sound_choice(v) {
                        err(
                            &mut out,
                            sub(&pp, &["sound"]),
                            format!("sound must be none or one of {}", FX_SOUNDS.join(", ")),
                        );
                    }
                }
                if let Some(v) = p.get("shake") {
                    if !v
                        .as_str()
                        .is_some_and(|s| ["slice", "screen", "none"].contains(&s))
                    {
                        err(
                            &mut out,
                            sub(&pp, &["shake"]),
                            "shake must be slice, screen or none",
                        );
                    } else if p.get("effect").and_then(Json::as_str) != Some("slam") {
                        info(
                            &mut out,
                            sub(&pp, &["shake"]),
                            "shake only matters for the slam entrance",
                        );
                    }
                }
            }
        }
        "fx" => {
            // an impact (agents/FX.md)
            if !is_obj(p)
                || !p_obj
                    .unwrap()
                    .get("effect")
                    .and_then(Json::as_str)
                    .is_some_and(|e| FX_IMPACTS.contains(&e))
            {
                err(
                    &mut out,
                    sub(&pp, &["effect"]),
                    format!("fx needs params.effect: one of {}", FX_IMPACTS.join(", ")),
                );
            }
            if let Some(p) = p_obj {
                if let Some(v) = p.get("target") {
                    if v.as_str() != Some("slice") && v.as_str() != Some("screen") {
                        err(
                            &mut out,
                            sub(&pp, &["target"]),
                            "target must be slice or screen",
                        );
                    }
                }
                if let Some(v) = p.get("duration") {
                    if !num(v).is_some_and(|d| d > 0.0 && d <= FX_MAX_DURATION) {
                        warn(
                            &mut out,
                            sub(&pp, &["duration"]),
                            format!(
                                "duration is 1 … {} ms (the reader caps it)",
                                FX_MAX_DURATION as i64
                            ),
                        );
                    }
                }
                if let Some(v) = p.get("sound") {
                    if !is_fx_sound_choice(v) {
                        err(
                            &mut out,
                            sub(&pp, &["sound"]),
                            format!("sound must be none or one of {}", FX_SOUNDS.join(", ")),
                        );
                    }
                }
                if let Some(v) = p.get("wait") {
                    if !matches!(v, Json::Bool(_)) {
                        err(&mut out, sub(&pp, &["wait"]), "wait must be true/false");
                    }
                }
            }
        }
        _ => {}
    }
    if let Some(id) = e.get("id") {
        if !is_event_id(id) {
            err(
                &mut out,
                sub(path, &["id"]),
                "an event id is letters, digits, - and _ (the creator assigns it)",
            );
        }
    }
    if e.get("if").is_some() {
        check_condition(&mut out, e.get("if"), &sub(path, &["if"]), ctx);
    }
    if slice_event {
        let has_id = nonempty_str(e.get("id")).is_some();
        check_trigger(
            &mut out,
            e.get("trigger"),
            &sub(path, &["trigger"]),
            false,
            has_id,
        );
        check_layer(&mut out, e.get("layer"), &sub(path, &["layer"]));
    }
    out
}

// ── checkSliceItem / checkSlice ───────────────────────────────────────────────────────────────────────────────

/// `checkSliceItem` (validate.ts): a catalog item placed on a slice (`SliceItem`); its tap events are checked like a
/// group's script
fn check_slice_item(out: &mut Vec<Problem>, it: &Json, path: &[Seg], ctx: &CheckCtx) {
    if !it.is_object() {
        err(out, path.to_vec(), "item entry must be an object");
        return;
    }
    if nonempty_str(it.get("id")).is_none() {
        err(
            out,
            sub(path, &["id"]),
            "id is missing (pickups are remembered by it)",
        );
    }
    match nonempty_str(it.get("item")) {
        None => err(
            out,
            sub(path, &["item"]),
            "item is missing (a catalog item id)",
        ),
        Some(item_id) => {
            if ctx.items.is_some() && !ctx.items.unwrap().iter().any(|i| i == item_id) {
                warn(
                    out,
                    sub(path, &["item"]),
                    format!("\"{item_id}\" is not in the item catalog"),
                );
            }
        }
    }
    check_rect(
        out,
        it.get("rect"),
        &sub(path, &["rect"]),
        false,
        it.get("anchor"),
        false,
    );
    check_anchor(out, it.get("anchor"), &sub(path, &["anchor"]));
    if it.get("rotation").is_some() && num(it.get("rotation").unwrap()).is_none() {
        err(
            out,
            sub(path, &["rotation"]),
            "rotation must be a number (degrees)",
        );
    }
    check_layer(out, it.get("layer"), &sub(path, &["layer"]));
    if let Some(action) = it.get("action") {
        if !action
            .as_str()
            .is_some_and(|a| SLICE_ITEM_ACTIONS.contains(&a))
        {
            err(
                out,
                sub(path, &["action"]),
                format!("action must be one of {}", SLICE_ITEM_ACTIONS.join(", ")),
            );
        }
    }
    if let Some(qty) = it.get("qty") {
        if !is_int(qty) || num(qty).is_some_and(|q| q < 1.0) {
            err(out, sub(path, &["qty"]), "qty must be a whole number ≥ 1");
        }
    }
    if it.get("once").is_some() {
        err(out, sub(path, &["once"]), ONCE_GONE);
    }
    if let Some(repeat) = it.get("repeat") {
        if let Some(problem) = repeat_problem(Some(repeat)) {
            err(out, sub(path, &["repeat"]), problem);
        } else if it.get("action").and_then(Json::as_str) != Some("events") {
            info(
                out,
                sub(path, &["repeat"]),
                "repeat only matters for tap events (a pickup reappears by its respawn)",
            );
        } else if needs_ids(Some(repeat))
            && it
                .get("events")
                .and_then(Json::as_array)
                .is_some_and(|events| events.iter().any(|e| nonempty_str(e.get("id")).is_none()))
        {
            err(out, sub(path, &["repeat"]), format!("\"{}\" needs the events' ids (the reader's save game remembers them) – the creator assigns them", repeat_words(Some(repeat))));
        }
    }
    if let Some(respawn) = it.get("respawn") {
        // `ctx.itemRespawn && isStr(it.item) ? (ctx.itemRespawn[it.item] ?? null) : undefined`
        let rule = match (ctx.item_respawn, it.get("item").and_then(Json::as_str)) {
            (Some(map), Some(item)) => match map.get(item) {
                Some(r) if !matches!(r, Json::Null) => CatalogRule::Rule(r),
                _ => CatalogRule::Never,
            },
            _ => CatalogRule::Unknown,
        };
        if let Some(problem) = placement_respawn_problem(Some(respawn), rule) {
            err(out, sub(path, &["respawn"]), problem);
        }
        if it.get("action").and_then(Json::as_str) != Some("pickup") {
            info(
                out,
                sub(path, &["respawn"]),
                "respawn only matters for a pickup",
            );
        }
    }
    if it.get("variant").is_some() {
        check_variant(
            out,
            it.get("item"),
            it.get("variant"),
            &sub(path, &["variant"]),
            ctx,
        );
        if it.get("action").and_then(Json::as_str) != Some("pickup") {
            info(
                out,
                sub(path, &["variant"]),
                "the variant only matters for a pickup (and the icon here)",
            );
        }
    }
    if let Some(sound) = it.get("sound") {
        if !is_fx_sound_choice(sound) {
            err(
                out,
                sub(path, &["sound"]),
                format!("sound must be none or one of {}", FX_SOUNDS.join(", ")),
            );
        } else if it.get("action").and_then(Json::as_str) != Some("pickup") {
            info(
                out,
                sub(path, &["sound"]),
                "the sound only matters for a pickup",
            );
        }
    }
    if let Some(events) = it.get("events") {
        match events.as_array() {
            None => err(out, sub(path, &["events"]), "events must be an array"),
            Some(events) => {
                let base = sub(path, &["events"]);
                for (i, e) in events.iter().enumerate() {
                    out.extend(check_event(e, &at(&base, i), ctx, false));
                }
            }
        }
    }
    if it.get("action").and_then(Json::as_str) == Some("events")
        && !it
            .get("events")
            .and_then(Json::as_array)
            .is_some_and(|e| !e.is_empty())
    {
        warn(
            out,
            sub(path, &["events"]),
            "the tap runs events, but there are none",
        );
    }
}

/// `checkSlice` (validate.ts): one background tile of a group – its image, video, text boxes, items, audio, events
pub fn check_slice(s: &Json, path: &[Seg], ctx: &CheckCtx) -> Vec<Problem> {
    let mut out = Vec::new();
    if !s.is_object() {
        err(&mut out, path.to_vec(), "slice must be an object");
        return out;
    }
    // #1111 u4: a slice with `from` shows another representation of the story scene, so it needs no
    // picture of its own; without `from` the picture and its size are required (lazy loading reserves
    // the space; the audio triggers need real slice heights)
    let from_set = s.get("from").is_some_and(|f| !matches!(f, Json::Null));
    if !from_set {
        if nonempty_str(s.get("image")).is_none() {
            err(&mut out, sub(path, &["image"]), "slice.image is missing");
        }
        for key in ["width", "height"] {
            let v = s.get(key);
            if !num(v.unwrap_or(&Json::Null)).is_some_and(|n| n > 0.0) {
                err(
                    &mut out,
                    sub(path, &[key]),
                    format!(
                        "slice.{key} is missing (px of the image, the standard is {} × {})",
                        DEFAULT_SLICE_WIDTH as i64, 624
                    ),
                );
            }
        }
    }
    if let Some(w) = num(s.get("width").unwrap_or(&Json::Null)) {
        if w > 0.0 && w != DEFAULT_SLICE_WIDTH {
            warn(
                &mut out,
                sub(path, &["width"]),
                format!(
                    "slices are {} px wide (this one is {})",
                    DEFAULT_SLICE_WIDTH as i64,
                    js_display(s.get("width"))
                ),
            );
        }
    }
    if let Some(v) = s.get("sensitive") {
        if !matches!(v, Json::Bool(_)) {
            err(
                &mut out,
                sub(path, &["sensitive"]),
                "slice.sensitive must be true or false",
            );
        }
    }
    if let Some(v) = s.get("shot") {
        if !v.as_str().is_some_and(is_shot_id) {
            err(
                &mut out,
                sub(path, &["shot"]),
                "slice.shot must be a storyboard shot id like sb-25-4",
            );
        }
    }
    // #1111: `from` shows another representation of the story scene – a scene through a camera, a
    // still, a picture rep; which representation it names is the story's check (story.rs problems)
    if let Some(from) = s.get("from") {
        let fp = sub(path, &["from"]);
        if !is_obj(Some(from)) || nonempty_str(from.get("rep")).is_none() {
            err(&mut out, fp.clone(), "slice.from must be { rep, camera? } – the representation the slice shows");
        } else if from.get("camera").is_some() && nonempty_str(from.get("camera")).is_none() {
            err(&mut out, sub(&fp, &["camera"]), "slice.from.camera must be a camera shot id");
        }
    }
    if let Some(variants) = s.get("imageVariants") {
        match variants.entries() {
            None => err(
                &mut out,
                sub(path, &["imageVariants"]),
                "imageVariants must be { low, medium, high } (1x / 2x / 3x paths)",
            ),
            Some(entries) => {
                for (level, file) in entries {
                    let vp = sub(&sub(path, &["imageVariants"]), &[level]);
                    if !["low", "medium", "high"].contains(&level.as_str()) {
                        err(
                            &mut out,
                            vp,
                            "imageVariants levels are low / medium / high (1x / 2x / 3x)",
                        );
                    } else if nonempty_str(Some(file)).is_none() {
                        err(&mut out, vp, "an image variant is a CDN path");
                    }
                }
            }
        }
    }
    if s.get("video").is_some() {
        let video = s.get("video");
        let video_obj = video.filter(|v| v.is_object());
        if !is_obj(video) || nonempty_str(video_obj.unwrap().get("src")).is_none() {
            err(
                &mut out,
                sub(path, &["video", "src"]),
                "video.src is missing (an .mp4 on the CDN)",
            );
        } else if !is_video_path(video_obj.unwrap().get("src").unwrap().as_str().unwrap()) {
            warn(
                &mut out,
                sub(path, &["video", "src"]),
                "video.src is not a video path (.mp4, .webm)",
            );
        }
        if is_obj(video) && video_obj.unwrap().get("sources").is_some() {
            err(&mut out, sub(path, &["video", "sources"]), "video.sources is replaced by video.variants { low, medium, high } (one file per quality level)");
        }
        if let Some(variants) = video_obj.and_then(|v| v.get("variants")) {
            match variants.entries() {
                None => err(
                    &mut out,
                    sub(path, &["video", "variants"]),
                    "video.variants must be { low?, medium?, high? } (480p / 720p / 1080p files)",
                ),
                Some(entries) => {
                    for (level, file) in entries {
                        let vp = sub(path, &["video", "variants", level]);
                        if !is_media_quality(&Json::String(level.clone())) {
                            err(
                                &mut out,
                                vp,
                                format!("unknown quality level \"{level}\" (low, medium, high)"),
                            );
                        } else if nonempty_str(Some(file)).is_none() {
                            err(
                                &mut out,
                                vp,
                                format!("video.variants.{level} is missing (an .mp4 on the CDN)"),
                            );
                        } else if !is_video_path(file.as_str().unwrap()) {
                            warn(
                                &mut out,
                                vp,
                                format!("video.variants.{level} is not a video path (.mp4, .webm)"),
                            );
                        }
                    }
                }
            }
        }
        for key in ["loop", "autoplay", "player", "controls"] {
            if let Some(v) = video_obj.and_then(|v| v.get(key)) {
                if !matches!(v, Json::Bool(_)) {
                    err(
                        &mut out,
                        sub(path, &["video", key]),
                        format!("video.{key} must be true or false"),
                    );
                }
            }
        }
        if let Some(vp) = video_obj.and_then(|v| v.get("viewport")) {
            match vp.entries() {
                None => err(
                    &mut out,
                    sub(path, &["video", "viewport"]),
                    "video.viewport must be { position?, fit? }",
                ),
                Some(_) => {
                    if let Some(v) = vp.get("position") {
                        if !v
                            .as_str()
                            .is_some_and(|s| ["top", "center", "bottom"].contains(&s))
                        {
                            err(
                                &mut out,
                                sub(path, &["video", "viewport", "position"]),
                                "viewport.position must be top, center or bottom",
                            );
                        }
                    }
                    if let Some(v) = vp.get("fit") {
                        if !v.as_str().is_some_and(|s| VIEWPORT_FITS.contains(&s)) {
                            err(&mut out, sub(path, &["video", "viewport", "fit"]), "viewport.fit must be contain (show all), width (fit width), height (fit height) or cover (fill, cropped)");
                        }
                    }
                    if s.get("dialog")
                        .and_then(Json::as_array)
                        .is_some_and(|d| !d.is_empty())
                    {
                        warn(&mut out, sub(path, &["dialog"]), "text boxes are placed on the reading column; on a full-viewport video they do not follow the video");
                    }
                }
            }
        }
        if let Some(fr) = video_obj.and_then(|v| v.get("frame")) {
            let fp = sub(path, &["video", "frame"]);
            match fr.entries() {
                None => err(
                    &mut out,
                    fp,
                    "video.frame must be { ratio, fit?, position? }",
                ),
                Some(_) => {
                    match parse_frame_ratio(fr.get("ratio").unwrap_or(&Json::Null)) {
                        None => err(
                            &mut out,
                            sub(&fp, &["ratio"]),
                            "frame.ratio must be \"w:h\" or [w, h] (e.g. \"9:16\")",
                        ),
                        Some(_)
                            if !is_frame_ratio_allowed(fr.get("ratio").unwrap_or(&Json::Null)) =>
                        {
                            err(
                                &mut out,
                                sub(&fp, &["ratio"]),
                                "frame.ratio must be between 4:1 and 1:4",
                            )
                        }
                        _ => {
                            let width = num(s.get("width").unwrap_or(&Json::Null))
                                .filter(|w| *w > 0.0)
                                .unwrap_or(DEFAULT_SLICE_WIDTH);
                            if let Some(size) =
                                frame_slice_size(fr.get("ratio").unwrap_or(&Json::Null), width)
                            {
                                if let Some(h) = num(s.get("height").unwrap_or(&Json::Null)) {
                                    if (h - size.1).abs() > 1.0 {
                                        let ratio_text = js_display(fr.get("ratio"));
                                        let height_text = js_display(s.get("height"));
                                        warn(
                                            &mut out,
                                            sub(path, &["height"]),
                                            format!("the slice height {height_text} doesn't follow the frame {ratio_text} ({} × {})", size.0, size.1),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    if let Some(v) = fr.get("fit") {
                        if !v.as_str().is_some_and(|s| VIEWPORT_FITS.contains(&s)) {
                            err(
                                &mut out,
                                sub(&fp, &["fit"]),
                                "frame.fit must be contain, width, height or cover",
                            );
                        }
                    }
                    if let Some(v) = fr.get("position") {
                        if !v
                            .as_str()
                            .is_some_and(|s| ["top", "center", "bottom"].contains(&s))
                        {
                            err(
                                &mut out,
                                sub(&fp, &["position"]),
                                "frame.position must be top, center or bottom",
                            );
                        }
                    }
                    if video_obj.unwrap().get("viewport").is_some() {
                        warn(
                            &mut out,
                            fp,
                            "a full-viewport video ignores the frame (the box is the viewport)",
                        );
                    }
                }
            }
        }
    }
    if let Some(dialog) = s.get("dialog") {
        match dialog.as_array() {
            None => err(&mut out, sub(path, &["dialog"]), "dialog must be an array"),
            Some(dialog) => {
                let base = sub(path, &["dialog"]);
                for (i, d) in dialog.iter().enumerate() {
                    out.extend(check_dialog(d, &at(&base, i)));
                }
            }
        }
    }
    if let Some(items) = s.get("items") {
        match items.as_array() {
            None => err(&mut out, sub(path, &["items"]), "items must be an array"),
            Some(items) => {
                let base = sub(path, &["items"]);
                for (i, it) in items.iter().enumerate() {
                    check_slice_item(&mut out, it, &at(&base, i), ctx);
                }
                let ids: Vec<&str> = items
                    .iter()
                    .filter_map(|it| it.get("id").and_then(Json::as_str))
                    .collect();
                for (i, id) in ids.iter().enumerate() {
                    if ids.iter().position(|x| x == id) != Some(i) {
                        err(
                            &mut out,
                            sub(path, &["items"]),
                            format!("item id \"{id}\" is used twice on this slice"),
                        );
                    }
                }
            }
        }
    }
    // collage pieces on the picture (collage.ts, research/COLLAGE.md §3)
    if let Some(pieces) = s.get("pieces") {
        let base = sub(path, &["pieces"]);
        for mut problem in collage_problems(Some(pieces), CollageHost::Slice, ctx.presets) {
            let mut prefixed = base.clone();
            prefixed.extend(problem.path);
            problem.path = prefixed;
            out.push(problem);
        }
        if s.get("video").is_some() && pieces.as_array().is_some_and(|l| !l.is_empty()) {
            warn(
                &mut out,
                sub(path, &["pieces"]),
                "pieces are shown on picture slices only – not on this video",
            );
        }
    }
    if let Some(audio) = s.get("audio") {
        if !audio.is_object() {
            err(&mut out, sub(path, &["audio"]), "audio must be an object");
        } else {
            let track_ids: Vec<Json> = ctx
                .audio
                .and_then(|a| a.get("music"))
                .and_then(|m| m.get("tracks"))
                .and_then(Json::as_array)
                .map(|ts| {
                    ts.iter()
                        .map(|t| t.get("id").cloned().unwrap_or(Json::Null))
                        .collect()
                })
                .unwrap_or_default();
            let tracks = audio
                .get("music")
                .and_then(|m| m.get("tracks"))
                .and_then(Json::as_array)
                .unwrap_or(&[]);
            for (i, t) in tracks.iter().enumerate() {
                let tp = sub(path, &["audio", "music", "tracks"]);
                let tp = at(&tp, i);
                let id = t.get("id").cloned().unwrap_or(Json::Null);
                if !track_ids.iter().any(|x| crate::json::deep_equal(x, &id)) {
                    err(
                        &mut out,
                        sub(&tp, &["id"]),
                        format!(
                            "music track \"{}\" is not in the chapter's audio.music.tracks",
                            js_display(t.get("id"))
                        ),
                    );
                }
                if !num(t.get("volume").unwrap_or(&Json::Null))
                    .is_some_and(|v| (0.0..=1.0).contains(&v))
                {
                    err(&mut out, sub(&tp, &["volume"]), "volume must be 0…1");
                }
            }
            let sample_ids: Vec<Json> = ctx
                .audio
                .and_then(|a| a.get("sampleLibrary"))
                .and_then(Json::as_array)
                .map(|ts| {
                    ts.iter()
                        .map(|t| t.get("id").cloned().unwrap_or(Json::Null))
                        .collect()
                })
                .unwrap_or_default();
            let check_samples = |out: &mut Vec<Problem>, list: Option<&Json>, base: Vec<Seg>| {
                let samples: &[Json] = list.and_then(Json::as_array).unwrap_or(&[]);
                for (i, smp) in samples.iter().enumerate() {
                    let sp = at(&base, i);
                    let id = smp.get("id").cloned().unwrap_or(Json::Null);
                    if !sample_ids.iter().any(|x| crate::json::deep_equal(x, &id)) {
                        err(
                            out,
                            sub(&sp, &["id"]),
                            format!(
                                "sample \"{}\" is not in the chapter's sampleLibrary",
                                js_display(smp.get("id"))
                            ),
                        );
                    }
                    if let Some(v) = smp.get("volume") {
                        if !num(v).is_some_and(|v| (0.0..=1.0).contains(&v)) {
                            err(out, sub(&sp, &["volume"]), "volume must be 0…1");
                        }
                    }
                    check_trigger(out, smp.get("trigger"), &sub(&sp, &["trigger"]), true, true);
                    check_layer(out, smp.get("layer"), &sub(&sp, &["layer"]));
                }
            };
            check_samples(
                &mut out,
                audio.get("audio").and_then(|a| a.get("samples")),
                sub(path, &["audio", "audio", "samples"]),
            );
            if let Some(misplaced) = audio.get("samples").and_then(Json::as_array) {
                warn(&mut out, sub(path, &["audio", "samples"]), "samples at audio.samples are never played – the reader reads audio.audio.samples (move them)");
                check_samples(
                    &mut out,
                    Some(&Json::Array(misplaced.to_vec())),
                    sub(path, &["audio", "samples"]),
                );
            }
        }
    }
    if let Some(events) = s.get("events") {
        match events.as_array() {
            None => err(&mut out, sub(path, &["events"]), "events must be an array"),
            Some(events) => {
                let base = sub(path, &["events"]);
                for (i, e) in events.iter().enumerate() {
                    out.extend(check_event(e, &at(&base, i), ctx, true));
                }
            }
        }
    }
    out
}

// ── group-level checks (checkScriptPoints / checkDialogRefs / vnFlowOf / stageProblems / checkVnFlow /
//    checkSliceEdges / checkRendererParams / checkGroupLinks) ──────────────────────────────────────────────────

/**
 * `checkScriptPoints` (validate.ts): the named points of a group's script are unique, and every divert (event,
 * choice action, slice event) goes to one that exists – slice events divert into their group's script.
 */
fn check_script_points(out: &mut Vec<Problem>, g: &Json, path: &[Seg]) {
    let events: &[Json] = g.get("events").and_then(Json::as_array).unwrap_or(&[]);
    let mut names: HashMap<String, usize> = HashMap::new();
    for (i, e) in events.iter().enumerate() {
        let name = e
            .get("params")
            .and_then(|p| p.get("name"))
            .and_then(Json::as_str);
        if e.get("type").and_then(Json::as_str) != Some("label")
            || name.is_none_or(|n| n.is_empty())
        {
            continue;
        }
        let name = name.unwrap();
        if names.contains_key(name) {
            let mut p = sub(path, &["events"]);
            p.extend([Seg::Index(i), Seg::from("params"), Seg::from("name")]);
            err(out, p, format!("the point \"{name}\" is there twice"));
        } else {
            names.insert(name.to_string(), i);
        }
    }
    let check = |out: &mut Vec<Problem>, to: Option<&Json>, at: Vec<Seg>| {
        if let Some(to) = nonempty_str(to) {
            if !names.contains_key(to) {
                err(
                    out,
                    at,
                    format!("there is no point \"{to}\" in this group's script"),
                );
            }
        }
    };
    let scan = |out: &mut Vec<Problem>, list: &[Json], base: &[Seg]| {
        for (i, e) in list.iter().enumerate() {
            let Some(ty) = e.get("type").and_then(Json::as_str) else {
                continue;
            };
            if ty == "divert" {
                let mut p = base.to_vec();
                p.extend([Seg::Index(i), Seg::from("params"), Seg::from("to")]);
                check(out, e.get("params").and_then(|p| p.get("to")), p);
            }
            if ty == "addChoice" {
                let os = e.get("params").and_then(|p| p.get("onSelect"));
                let acts: Vec<&Json> = match os {
                    Some(Json::Array(items)) => items.iter().collect(),
                    Some(v) => vec![v],
                    None => vec![],
                };
                for (ai, a) in acts.iter().enumerate() {
                    if is_obj(a.get("divert")) {
                        let mut p = base.to_vec();
                        p.extend([Seg::Index(i), Seg::from("params"), Seg::from("onSelect")]);
                        if matches!(os, Some(Json::Array(_))) {
                            p.push(Seg::Index(ai));
                        }
                        p.extend([Seg::from("divert"), Seg::from("to")]);
                        check(out, a.get("divert").unwrap().get("to"), p);
                    }
                }
            }
        }
    };
    scan(out, events, &sub(path, &["events"]));
    for (si, s) in g
        .get("slices")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        if let Some(events) = s.get("events").and_then(Json::as_array) {
            let mut base = sub(path, &["slices"]);
            base.extend([Seg::Index(si), Seg::from("events")]);
            scan(out, events, &base);
        }
    }
}

/// `checkDialogRefs` (validate.ts): showTextBox events reveal a text box by id – the box must be in the group (a
/// slice's event may reveal a box anchored on another slice; TEXT-ACROSS-SLICES.md §5 step 2)
fn check_dialog_refs(
    out: &mut Vec<Problem>,
    events: &[Json],
    slices: &[Json],
    path: &[Seg],
    where_: &str,
) {
    let ids: HashSet<&str> = slices
        .iter()
        .flat_map(|s| {
            s.get("dialog")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .filter_map(|d| d.get("id").and_then(Json::as_str))
        })
        .collect();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for (i, e) in events.iter().enumerate() {
        let ref_ = if e.get("type").and_then(Json::as_str) == Some("showTextBox") {
            e.get("params")
                .and_then(|p| p.get("dialog"))
                .and_then(Json::as_str)
                .filter(|r| !r.is_empty())
        } else {
            None
        };
        let Some(ref_) = ref_ else { continue };
        let mut p = at(path, i);
        p.extend([Seg::from("params"), Seg::from("dialog")]);
        if !ids.contains(ref_) {
            warn(
                out,
                p.clone(),
                format!("text box \"{ref_}\" is not on {where_} – the event shows nothing"),
            );
        }
        if let Some(first) = seen.get(ref_) {
            info(
                out,
                p,
                format!(
                    "text box \"{ref_}\" is revealed by event {} already",
                    first + 1
                ),
            );
        } else {
            seen.insert(ref_, i);
        }
    }
}

/// a group's VN events in reading order (validate.ts `vnFlowOf`): the group's script first, then the slices' events
/// (paths relative to the group)
fn vn_flow_of(g: &Json) -> Vec<(&Json, Vec<Seg>)> {
    let mut flow = Vec::new();
    if !g.is_object() {
        return flow;
    }
    for (i, e) in g
        .get("events")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        flow.push((e, vec!["events".into(), Seg::Index(i)]));
    }
    for (si, s) in g
        .get("slices")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        for (i, e) in s
            .get("events")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            flow.push((
                e,
                vec![
                    "slices".into(),
                    Seg::Index(si),
                    "events".into(),
                    Seg::Index(i),
                ],
            ));
        }
    }
    flow
}

/// one stage problem of a group (validate.ts StageProblem): `event` = the event's path relative to the group,
/// `at` = the field the warning is on
#[derive(Clone, Debug, PartialEq)]
pub struct StageProblem {
    pub kind: &'static str, // "speaks" | "leaves"
    pub id: String,
    pub event: Vec<Seg>,
    pub at: Vec<Seg>,
}

/**
 * `stageProblems` (validate.ts): the stage walk of a group – who speaks (showMessage, askText) without having
 * joined, who leaves without being there. Joining again is fine (the reader updates the character on stage).
 */
pub fn stage_problems(g: &Json) -> Vec<StageProblem> {
    let id_of = |r: &Json| -> String {
        let raw = if r.is_object() {
            r.get("character")
                .filter(|v| !matches!(v, Json::Null))
                .or_else(|| r.get("name"))
        } else {
            None
        };
        match nonempty_str(raw) {
            Some(raw) => {
                resolve_character_id(raw, r.get("persona").and_then(Json::as_str)).character
            }
            None => String::new(),
        }
    };
    let mut out = Vec::new();
    let mut on_stage: HashSet<String> = HashSet::new();
    for (e, ep) in vn_flow_of(g) {
        if !e.is_object() {
            continue;
        }
        let p = e
            .get("params")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or(Json::Object(vec![]));
        match e.get("type").and_then(Json::as_str) {
            Some("joinScene") | Some("leaveScene") => {
                let ty = e.get("type").unwrap().as_str().unwrap();
                for (i, ch) in p
                    .get("characters")
                    .and_then(Json::as_array)
                    .unwrap_or(&[])
                    .iter()
                    .enumerate()
                {
                    let id = id_of(ch);
                    if id.is_empty() {
                        continue;
                    }
                    if ty == "joinScene" {
                        on_stage.insert(id);
                    } else {
                        if !on_stage.contains(&id) {
                            let mut at = ep.clone();
                            at.extend([
                                Seg::from("params"),
                                Seg::from("characters"),
                                Seg::Index(i),
                            ]);
                            out.push(StageProblem {
                                kind: "leaves",
                                id: id.clone(),
                                event: ep.clone(),
                                at,
                            });
                        }
                        on_stage.remove(&id);
                    }
                }
            }
            Some("showMessage") | Some("askText") => {
                let id = id_of(&p);
                if !id.is_empty() && !on_stage.contains(&id) {
                    let mut at = ep.clone();
                    at.extend([Seg::from("params"), Seg::from("character")]);
                    out.push(StageProblem {
                        kind: "speaks",
                        id,
                        event: ep.clone(),
                        at,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/**
 * `checkVnFlow` (validate.ts): the VN's logic in a group – the stage (a speaker who isn't there) and choices added
 * before they are shown and shown once added. Warnings.
 */
fn check_vn_flow(out: &mut Vec<Problem>, g: &Json, path: &[Seg]) {
    let flow: Vec<(&Json, Vec<Seg>)> = vn_flow_of(g)
        .into_iter()
        .map(|(e, ep)| {
            let mut p = path.to_vec();
            p.extend(ep);
            (e, p)
        })
        .collect();
    if flow.is_empty() {
        return;
    }
    for s in stage_problems(g) {
        let mut p = path.to_vec();
        p.extend(s.at);
        warn(
            out,
            p,
            if s.kind == "leaves" {
                format!("{} leaves the scene without having joined it", s.id)
            } else {
                format!(
                    "{} speaks without being in the scene – add a joinScene before",
                    s.id
                )
            },
        );
    }
    let mut choices: Vec<Vec<Seg>> = Vec::new();
    for (e, ep) in &flow {
        if !e.is_object() {
            continue;
        }
        match e.get("type").and_then(Json::as_str) {
            // the script leaves here (another point / page): choices added before are never shown
            Some("divert") | Some("jumpTo") if !is_obj(e.get("if")) => {
                for cp in choices.drain(..) {
                    warn(
                        out,
                        cp,
                        "addChoice is never shown – add a showChoices after it",
                    );
                }
            }
            Some("addChoice") => choices.push(ep.clone()),
            Some("showChoices") => {
                if choices.is_empty() {
                    warn(
                        out,
                        ep.clone(),
                        "showChoices without an addChoice before it (nothing to choose)",
                    );
                }
                choices.clear();
            }
            _ => {}
        }
    }
    for cp in choices {
        warn(
            out,
            cp,
            "addChoice is never shown – add a showChoices after it",
        );
    }
}

/**
 * `checkSliceEdges` (validate.ts): what reaches over a slice's edge (slice-edges.ts) – a warning per cut edge and
 * per collision; an old-style click / hover area: only the part on its own slice reacts.
 */
fn check_slice_edges(out: &mut Vec<Problem>, g: &Json, path: &[Seg]) {
    for (si, s) in g
        .get("slices")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .enumerate()
    {
        if !s.is_object() {
            continue;
        }
        let edges = slice_edges(g, si);
        let sp = sub(path, &["slices"]);
        let sp = at(&sp, si);
        // report(box, at, what): one warning per cut edge the box reaches
        let report = |out: &mut Vec<Problem>,
                      box_: Option<super::slice_edges::EdgeBox>,
                      at_: Vec<Seg>,
                      what: &str| {
            let Some(box_) = box_ else { return };
            for (side, edge) in crossed_edges(&box_, &edges) {
                if edge != "open" {
                    warn(
                        out,
                        at_.clone(),
                        format!("{what} reaches {}", edge_reason(edge, side)),
                    );
                }
            }
        };
        for (di, d) in s
            .get("dialog")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            let fit_width = is_obj(d.get("rect")) && dialog_fit(d) == "width";
            let mut at_ = sub(&sp, &["dialog"]);
            at_.extend([Seg::Index(di), Seg::from("rect")]);
            report(
                out,
                dialog_box(d),
                at_,
                if fit_width {
                    "the text box (auto width: set a max width)"
                } else {
                    "the text box"
                },
            );
        }
        for (ii, it) in s
            .get("items")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            let mut at_ = sub(&sp, &["items"]);
            at_.extend([Seg::Index(ii), Seg::from("rect")]);
            report(
                out,
                if it.is_object() {
                    rect_box(it.get("rect"), it.get("anchor").unwrap_or(&Json::Null))
                } else {
                    None
                },
                at_,
                "the item",
            );
        }
        // an old-style click / hover area: only the part on its own slice reacts
        let area = |out: &mut Vec<Problem>, rect: Option<&Json>, at_: Vec<Seg>| {
            if let Some(box_) = rect_box(rect, &Json::Null) {
                if !crossed_edges(&box_, &edges).is_empty() {
                    warn(
                        out,
                        at_,
                        "the area reaches past its slice – only the part on its own slice reacts",
                    );
                }
            }
        };
        for (ei, e) in s
            .get("events")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .enumerate()
        {
            if is_obj(e.get("trigger")) {
                let mut at_ = sub(&sp, &["events"]);
                at_.extend([Seg::Index(ei), Seg::from("trigger"), Seg::from("rect")]);
                area(out, e.get("trigger").unwrap().get("rect"), at_);
            }
        }
        let samples = s
            .get("audio")
            .and_then(|a| a.get("audio"))
            .and_then(|a| a.get("samples"))
            .and_then(Json::as_array)
            .unwrap_or(&[]);
        for (mi, smp) in samples.iter().enumerate() {
            if is_obj(smp.get("trigger")) {
                let mut at_ = sub(&sp, &["audio", "audio", "samples"]);
                at_.extend([Seg::Index(mi), Seg::from("trigger"), Seg::from("rect")]);
                area(out, smp.get("trigger").unwrap().get("rect"), at_);
            }
        }
    }
    for hit in dialog_collisions(g) {
        let mut p = sub(path, &["slices"]);
        p.extend([
            Seg::Index(hit.slice),
            Seg::from("dialog"),
            Seg::Index(hit.dialog),
            Seg::from("rect"),
        ]);
        warn(out, p, format!("covered by '{}' on slice {} – the later slice paints on top (move one, or anchor this box on slice {})", hit.by_label, hit.by_slice + 1, hit.by_slice + 1));
    }
}

/**
 * `checkRendererParams` (validate.ts): a group's layout params (FEATURES 10.100 §8) – only `endless` (a horizontal
 * group as the endless band); the band loops while the slices side by side, minus the widest, are wider than the window.
 */
fn check_renderer_params(out: &mut Vec<Problem>, g: &Json, path: &[Seg]) {
    let Some(params) = g.get("renderer").and_then(|r| r.get("params")) else {
        return;
    };
    let at_ = sub(path, &["renderer", "params"]);
    if !params.is_object() {
        err(out, at_, "renderer.params must be an object { endless? }");
        return;
    }
    for (key, _) in params.entries().unwrap() {
        if key != "endless" {
            err(out, sub(&at_, &[key]), format!("renderer.params.{key} is gone – a horizontal group is the pinned strip, {{ endless: true }} makes it the endless band (stored documents: run the migration 2026-10-16-endless-strip)"));
        }
    }
    let Some(endless) = params.get("endless") else {
        return;
    };
    if !matches!(endless, Json::Bool(_)) {
        err(
            out,
            sub(&at_, &["endless"]),
            "endless must be true or false",
        );
        return;
    }
    if endless != &Json::Bool(true) {
        return;
    }
    if g.get("renderer")
        .and_then(|r| r.get("type"))
        .and_then(Json::as_str)
        != Some("horizontal")
    {
        warn(
            out,
            sub(&at_, &["endless"]),
            "endless is ignored: only a horizontal group runs as the endless band",
        );
        return;
    }
    let ratios: Vec<f64> = g
        .get("slices")
        .and_then(Json::as_array)
        .unwrap_or(&[])
        .iter()
        .filter_map(|s| {
            match (
                num(s.get("width").unwrap_or(&Json::Null)),
                num(s.get("height").unwrap_or(&Json::Null)),
            ) {
                (Some(w), Some(h)) if w > 0.0 && h > 0.0 => Some(w / h),
                _ => None,
            }
        })
        .collect();
    if ratios.is_empty() {
        return;
    }
    let span =
        ratios.iter().sum::<f64>() - ratios.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    if span < ENDLESS_PHONE_WINDOW {
        warn(
            out,
            sub(&at_, &["endless"]),
            format!(
                "too narrow to loop on a portrait phone: the slices side by side, minus the widest, are {:.2} screen heights wide (a phone needs {}) – the band shows narrowed or stands still; add slices or leave it the pinned strip",
                span, ENDLESS_PHONE_WINDOW
            ),
        );
    }
}

/// `checkGroupLinks` (validate.ts): linked groups – `continues` a boolean, `end` { target, auto? } (ignored on a
/// group that continues)
fn check_group_links(out: &mut Vec<Problem>, g: &Json, path: &[Seg], ctx: &CheckCtx) {
    if let Some(v) = g.get("continues") {
        if !matches!(v, Json::Bool(_)) {
            err(
                out,
                sub(path, &["continues"]),
                "continues must be true or false",
            );
        }
    }
    let Some(end) = g.get("end") else { return };
    if !end.is_object() {
        err(
            out,
            sub(path, &["end"]),
            "end must be an object { target, auto? }",
        );
        return;
    }
    check_target(out, end.get("target"), &sub(path, &["end", "target"]), ctx);
    if let Some(v) = end.get("auto") {
        if !matches!(v, Json::Bool(_)) {
            err(
                out,
                sub(path, &["end", "auto"]),
                "end.auto must be true or false",
            );
        }
    }
    if g.get("continues") == Some(&Json::Bool(true)) {
        warn(out, sub(path, &["end"]), "end is ignored: the group continues into the next group (only a chain's last group has an end)");
    }
}

/**
 * `checkGroup` (validate.ts): one webtoon scene of a chapter – renderer, id, slices, script, the group's edge reach,
 * stage walk and links. `path` is the group's place in the document (`checkChapter`'s `at(gi)`).
 */
pub fn check_group(g: &Json, path: &[Seg], ctx: &CheckCtx) -> Vec<Problem> {
    let mut out = Vec::new();
    if !g.is_object() {
        err(&mut out, path.to_vec(), "group must be an object");
        return out;
    }
    // #1111 u4: a missing `renderer` reads vertical – as in Story's `page` (story.rs) and the reader
    // (`groupLayout`, the same core rule); only a present but unknown type is an error
    if let Some(renderer) = g.get("renderer").filter(|r| !matches!(r, Json::Null)) {
        if !renderer
            .get("type")
            .and_then(Json::as_str)
            .is_some_and(|t| ["vertical", "horizontal"].contains(&t))
        {
            err(
                &mut out,
                sub(path, &["renderer", "type"]),
                "renderer.type must be vertical or horizontal",
            );
        }
    }
    check_renderer_params(&mut out, g, path);
    match nonempty_str(g.get("id")) {
        None => err(
            &mut out,
            sub(path, &["id"]),
            "group needs an id (its address: jumps and ?label= links name it)",
        ),
        Some(id) if !is_group_id(id) => err(
            &mut out,
            sub(path, &["id"]),
            format!(
                "group id \"{id}\": letters, digits, - and _ only, starting with a letter or digit"
            ),
        ),
        _ => {}
    }
    let slices = g.get("slices").and_then(Json::as_array);
    let events = g.get("events").and_then(Json::as_array);
    if slices.is_none() && events.is_none() {
        err(&mut out, path.to_vec(), "group needs slices or events");
    }
    if let Some(slices) = slices {
        if slices.is_empty() && !g.get("events").is_some_and(truthy) {
            warn(&mut out, sub(path, &["slices"]), "group has no slices");
        }
        let base = sub(path, &["slices"]);
        for (i, s) in slices.iter().enumerate() {
            out.extend(check_slice(s, &at(&base, i), ctx));
        }
        check_slice_edges(&mut out, g, path);
        // the slices' and their placed items' showTextBox events: the box anywhere in the group
        for (si, s) in slices.iter().enumerate() {
            if !s.is_object() {
                continue;
            }
            let sp = at(&sub(path, &["slices"]), si);
            if let Some(events) = s.get("events").and_then(Json::as_array) {
                check_dialog_refs(
                    &mut out,
                    events,
                    slices,
                    &sub(&sp, &["events"]),
                    "the group's slices",
                );
            }
            for (i, it) in s
                .get("items")
                .and_then(Json::as_array)
                .unwrap_or(&[])
                .iter()
                .enumerate()
            {
                if let Some(events) = it.get("events").and_then(Json::as_array) {
                    let mut ep = sub(&sp, &["items"]);
                    ep.extend([Seg::Index(i), Seg::from("events")]);
                    check_dialog_refs(&mut out, events, slices, &ep, "the group's slices");
                }
            }
        }
    }
    if let Some(events_v) = g.get("events") {
        match events_v.as_array() {
            None => err(&mut out, sub(path, &["events"]), "events must be an array"),
            Some(events) => {
                let base = sub(path, &["events"]);
                for (i, e) in events.iter().enumerate() {
                    out.extend(check_event(e, &at(&base, i), ctx, false));
                }
                check_dialog_refs(
                    &mut out,
                    events,
                    slices.unwrap_or(&[]),
                    &sub(path, &["events"]),
                    "the group's slices",
                );
            }
        }
    }
    check_script_points(&mut out, g, path);
    check_vn_flow(&mut out, g, path);
    // where the reader could get stuck (stuck.ts, owner 2026-10-06): refused – the save guard on the server too
    for p in stuck_points(std::slice::from_ref(g)) {
        let mut at_ = path.to_vec();
        at_.extend(p.path.iter().skip(2).cloned());
        err(&mut out, at_, stuck_message(&p));
    }
    check_group_links(&mut out, g, path, ctx);
    out
}
