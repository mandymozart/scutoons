//! The controls, on the kit's tokens. A control draws itself into the list and answers with where it landed; what a press
//! means stays with the caller, the state with its one owner. The look: a pressed segment in the pressed colours, small
//! uppercase spaced labels, one primary action per view, an arrow out on what leaves for elsewhere.
use crate::base::draw::{DrawList, Font};
pub use crate::base::draw::Rect;
use crate::base::tokens::Tokens;

/// `text` in at most `cols` characters, an ellipsis where it is cut
pub fn fit(text: &str, cols: usize) -> String {
    if text.chars().count() <= cols {
        return text.to_string();
    }
    let mut s: String = text.chars().take(cols.saturating_sub(1)).collect();
    if cols > 0 {
        s.push('…');
    }
    s
}

/// `text` in the sans face within `room` pixels at size `px`, an ellipsis where it is cut
pub fn fit_sans(d: &DrawList, px: f32, text: &str, room: f32) -> String {
    fit_face(d, Font::Sans, px, text, room)
}

/// `text` in `font` within `room` pixels at size `px`, an ellipsis where it is cut
pub fn fit_face(d: &DrawList, font: Font, px: f32, text: &str, room: f32) -> String {
    let width = |s: &str| d.measure(font, px, s, 0.0);
    if width(text) <= room {
        return text.to_string();
    }
    let mut s = String::new();
    for c in text.chars() {
        s.push(c);
        if width(&s) + width("…") > room {
            s.pop();
            break;
        }
    }
    if room > 0.0 {
        s.push('…');
    }
    s
}

/// Lossless soft-wrapped lines with byte offsets, for multiline text fields and their caret hits.
pub fn text_lines<'a>(d: &DrawList, px: f32, text: &'a str, room: f32) -> Vec<(usize, &'a str)> {
    let mut rows = Vec::new();
    let mut offset = 0;
    for line in text.split('\n') {
        let mut start = 0;
        let mut width = 0.0;
        for (at, character) in line.char_indices() {
            let step = d.sans_width(px, &character.to_string());
            if at > start && width + step > room {
                rows.push((offset + start, &line[start..at]));
                start = at;
                width = 0.0;
            }
            width += step;
        }
        rows.push((offset + start, &line[start..]));
        offset += line.len() + 1;
    }
    rows
}

/// a sentence on a filled strip, kept inside `max_x`
pub fn chip(d: &mut DrawList, t: &Tokens, at: (f32, f32), max_x: f32, text: &str, bad: bool) {
    let px = t.size.font;
    let w = d.sans_width(px, text) + 16.0;
    let x = at.0.min(max_x - w - 8.0).max(8.0);
    let h = px * 1.25 + 10.0;
    d.round_rect(x, at.1, w, h, t.size.radius, if bad { t.color.danger } else { t.color.surface_head });
    d.sans(x + 8.0, at.1 + 5.0, px, text, if bad { t.color.bright } else { t.color.text });
}

/// A status chip inside a zoomed card, sized and clipped to the available row.
pub fn status_chip(d: &mut DrawList, t: &Tokens, row: Rect, zoom: f32, text: &str, bad: bool) {
    let px = t.size.small * zoom;
    let pad = t.size.pad * zoom;
    let text = fit_sans(d, px, text, (row.w - 2.0 * pad).max(0.0));
    let w = (d.sans_width(px, &text) + 2.0 * pad).min(row.w);
    let h = row.h * 0.8;
    let r = Rect { y: row.y + (row.h - h) * 0.5, w, h, ..row };
    paint_chip(d, t, r, (px, pad), &text, if bad { "error" } else { "warning" });
}

/// a small uppercase label, letter-spaced; the width it took
pub fn label(d: &mut DrawList, t: &Tokens, x: f32, y: f32, text: &str, color: [f32; 4]) -> f32 {
    d.set(Font::Sans, x, y, t.size.label, &text.to_uppercase(), color, t.size.spacing)
}

/// how wide `label` draws `text`
pub fn label_width(d: &DrawList, t: &Tokens, text: &str) -> f32 {
    d.measure(Font::Sans, t.size.label, &text.to_uppercase(), t.size.spacing)
}

/// the arrow of an action that leads elsewhere, in a square of `size`
pub fn arrow_out(d: &mut DrawList, (x, y): (f32, f32), size: f32, color: [f32; 4]) {
    let (a, b) = ((x + size * 0.2, y + size * 0.8), (x + size * 0.8, y + size * 0.2));
    let thick = (size / 9.0).max(1.0);
    d.segment(a, b, thick, color);
    d.segment((b.0 - size * 0.45, b.1), b, thick, color);
    d.segment((b.0, b.1 + size * 0.45), b, thick, color);
}

/// the view's one primary action: the pressed fill and its ink, an arrow out when it leads elsewhere; its place
pub fn primary(d: &mut DrawList, t: &Tokens, r: Rect, text: &str, outward: bool) -> Rect {
    primary_in(d, t, r, text, outward, "rest")
}

/// the primary action in a state of the kit's `button_primary` (rest · hover · on · disabled)
pub fn primary_in(d: &mut DrawList, t: &Tokens, r: Rect, text: &str, outward: bool, state: &str) -> Rect {
    let s = t.kit("button_primary", state);
    let ink = s.faded(s.text.unwrap_or(t.color.pressed_text));
    if let Some(g) = s.ground {
        d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, s.faded(g));
    }
    let px = t.size.font;
    let w = d.sans_width(px, text);
    let tx = if outward { r.x + t.size.pad * 1.5 } else { r.x + (r.w - w) * 0.5 };
    d.sans(tx, r.y + (r.h - px * 1.25) * 0.5, px, text, ink);
    if outward {
        let s = px * 0.8;
        arrow_out(d, (r.x + r.w - t.size.pad * 1.5 - s, r.y + (r.h - s) * 0.5), s, ink);
    }
    r
}

/// where no pointer is
const AWAY: (f32, f32) = (f32::MIN, f32::MIN);

/// tabs side by side, one of them on (the kit's `tab`): no border at rest, the one on in the text colour, the others
/// muted; their places
pub fn pills(d: &mut DrawList, t: &Tokens, x: f32, y: f32, h: f32, names: &[&str], on: usize) -> Vec<Rect> {
    pills_rounded(d, t, (x, y, h), names, on, t.size.radius)
}

/// the same, a hover rounded by `radius` (inside a pill: the pill's radius less the inset, so their corners share a centre)
pub fn pills_rounded(d: &mut DrawList, t: &Tokens, (x, y, h): (f32, f32, f32), names: &[&str], on: usize, radius: f32) -> Vec<Rect> {
    tabs(d, t, (x, y, h), names, on, (radius, AWAY))
}

fn tab_width(d: &DrawList, t: &Tokens, name: &str) -> f32 {
    d.sans_width(t.size.small, name) + 2.0 * t.size.pad
}

/// A bordered pill with a row of concentric tabs.
pub fn pill_tabs(d: &mut DrawList, t: &Tokens, at: (f32, f32, f32), names: &[&str], on: usize, pointer: (f32, f32)) -> Vec<Rect> {
    let (x, y, h) = at;
    let inset = 2.0 * t.size.edge;
    let radius = h * 0.5;
    let w = 2.0 * inset + names.iter().map(|name| tab_width(d, t, name)).sum::<f32>()
        + 2.0 * t.size.edge * names.len().saturating_sub(1) as f32;
    let s = t.kit("pill", "rest");
    if let Some(ground) = s.ground {
        d.round_rect(x, y, w, h, radius, ground);
    }
    if let Some(border) = s.border {
        d.outline(x, y, w, h, (radius, t.size.edge), border);
    }
    tabs(d, t, (x + inset, y + inset, h - 2.0 * inset), names, on, (radius - inset, pointer))
}

/// the same with the pointer: the tab under it shows the kit's rounded hover border
pub fn tabs(d: &mut DrawList, t: &Tokens, (x, y, h): (f32, f32, f32), names: &[&str], on: usize, (radius, pointer): (f32, (f32, f32))) -> Vec<Rect> {
    let px = t.size.small;
    let mut cx = x;
    let mut out = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let r = Rect { x: cx, y, w: tab_width(d, t, name), h };
        let state = if r.has(pointer.0, pointer.1) {
            "hover"
        } else if i == on {
            "on"
        } else {
            "rest"
        };
        let ink = tab_frame(d, t, r, radius, state);
        d.sans(cx + t.size.pad, y + (h - px * 1.25) * 0.5, px, name, ink);
        out.push(r);
        cx += r.w + 2.0 * t.size.edge;
    }
    out
}

/// a segment's inset in its frame
fn segment_inset(t: &Tokens) -> f32 {
    2.0 * t.size.edge
}

/// how wide `segments` draws `names`
pub fn segments_width(d: &DrawList, t: &Tokens, names: &[&str]) -> f32 {
    names.iter().map(|n| d.sans_width(t.size.small, n) + 2.0 * t.size.pad).sum::<f32>() + 2.0 * segment_inset(t)
}

/// Segments (the kit's `segments`): one choice of a few in one frame, its line on the control ground; the one on in the
/// pressed fill, the one under the pointer on the hover ground, rounded concentric with the frame; each segment's place.
pub fn segments(d: &mut DrawList, t: &Tokens, (x, y, h): (f32, f32, f32), names: &[&str], on: usize, pointer: (f32, f32)) -> Vec<Rect> {
    let (px, inset, radius) = (t.size.small, segment_inset(t), t.size.radius);
    let inner = (radius - inset).max(0.0);
    let frame = t.kit("segments", "rest");
    let w = segments_width(d, t, names);
    if let Some(g) = frame.ground {
        d.round_rect(x, y, w, h, radius, g);
    }
    if let Some(b) = frame.border {
        d.outline(x, y, w, h, (radius, t.size.edge), b);
    }
    let mut cx = x + inset;
    let mut out = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let sw = d.sans_width(px, name) + 2.0 * t.size.pad;
        let r = Rect { x: cx, y: y + inset, w: sw, h: h - 2.0 * inset };
        let state = if i == on {
            "on"
        } else if r.has(pointer.0, pointer.1) {
            "hover"
        } else {
            "rest"
        };
        let s = t.kit("segments", state);
        if state != "rest" {
            if let Some(g) = s.ground {
                d.round_rect(r.x, r.y, r.w, r.h, inner, g);
            }
        }
        d.sans(cx + t.size.pad, y + (h - px * 1.25) * 0.5, px, name, s.text.unwrap_or(t.color.muted));
        // the place takes the frame's inset at both ends: the whole frame answers a press
        let from = if i == 0 { x } else { cx };
        let to = if i + 1 == names.len() { x + w } else { cx + sw };
        out.push(Rect { x: from, y, w: to - from, h });
        cx += sw;
    }
    out
}

/// the kit's badge height: a tree row less 8 edges
pub fn badge_height(t: &Tokens) -> f32 {
    t.size.tree_row - 8.0 * t.size.edge
}

/// how wide the kit's badge draws `text`
pub fn badge_width(d: &DrawList, t: &Tokens, text: &str) -> f32 {
    d.sans_width(t.size.label, text) + 2.5 * t.size.pad
}

/// The kit's badge at `(x, y)`: the kit's `chip`, on or at rest; its place
pub fn badge(d: &mut DrawList, t: &Tokens, at: (f32, f32), text: &str, on: bool) -> Rect {
    chip_in(d, t, at, text, if on { "on" } else { "rest" })
}

/// chips that are each on or off (a filter's facts) – the kit's badge – side by side and on to the next line at
/// `w`; their places and the height they took
pub fn chips(d: &mut DrawList, t: &Tokens, (x, y, w): (f32, f32, f32), names: &[&str], on: &[bool]) -> (Vec<Rect>, f32) {
    let (places, used) = chip_places(d, t, (x, y, w), names);
    for (i, (name, r)) in names.iter().zip(&places).enumerate() {
        let state = if on.get(i).copied().unwrap_or(false) { "on" } else { "rest" };
        paint_chip(d, t, *r, (t.size.label, t.size.pad * 1.25), name, state);
    }
    (places, used)
}

fn chip_places(d: &DrawList, t: &Tokens, (x, y, w): (f32, f32, f32), names: &[&str]) -> (Vec<Rect>, f32) {
    let (h, gap) = (badge_height(t), t.size.pad * 0.5);
    let (mut cx, mut cy) = (x, y);
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let cw = badge_width(d, t, name);
        if cx > x && cx + cw > x + w {
            cx = x;
            cy += h + gap;
        }
        out.push(Rect { x: cx, y: cy, w: cw, h });
        cx += cw + gap;
    }
    let used = if names.is_empty() { 0.0 } else { cy + h - y };
    (out, used)
}

#[derive(Clone, Copy)]
pub enum ChildHit<T> {
    Trigger(T),
    Panel,
    Sibling,
    Outside,
}

#[derive(Clone, Copy)]
pub struct ChildFrame<T> {
    pub id: T,
    pub opacity: f32,
    pub offset_y: f32,
}

/// Pointer deadlines and presentation are independent: a fading-out panel has no actions.
pub struct TimedChild<T> {
    active: Option<T>,
    pending: Option<(std::time::Instant, Option<T>)>,
    transition: Option<(std::time::Instant, ChildFrame<T>)>,
}

impl<T> Default for TimedChild<T> {
    fn default() -> Self {
        Self { active: None, pending: None, transition: None }
    }
}

impl<T: Copy + Eq> TimedChild<T> {
    pub fn active(&self) -> Option<T> {
        self.active
    }

    pub fn cancel_wait(&mut self) {
        self.pending = None;
    }

    pub fn set(&mut self, id: Option<T>, now: std::time::Instant, motion: bool) {
        self.cancel_wait();
        if self.active == id {
            return;
        }
        let previous = self.frame(now, motion);
        self.transition = match id {
            Some(id) => Some((now, previous.filter(|f| f.id == id).unwrap_or(ChildFrame { id, opacity: 0.0, offset_y: 4.0 }))),
            None => previous.map(|f| (now, f)),
        };
        self.active = id;
    }

    pub fn pointer(&mut self, hit: ChildHit<T>, now: std::time::Instant, motion: bool) {
        use std::time::Duration;
        match hit {
            ChildHit::Trigger(id) if self.active != Some(id) => {
                self.pending = Some((now + Duration::from_millis(150), Some(id)));
            }
            ChildHit::Outside if self.active.is_some() => {
                if !matches!(self.pending, Some((_, None))) {
                    self.pending = Some((now + Duration::from_millis(250), None));
                }
            }
            ChildHit::Sibling => self.set(None, now, motion),
            _ => self.cancel_wait(),
        }
    }

    pub fn tick(&mut self, now: std::time::Instant, motion: bool) {
        if let Some((deadline, id)) = self.pending {
            if now >= deadline {
                self.set(id, deadline, motion);
            }
        }
    }

    pub fn frame(&self, now: std::time::Instant, motion: bool) -> Option<ChildFrame<T>> {
        let (at, start) = self.transition?;
        let opening = self.active.is_some();
        let duration = if opening { 0.120 } else { 0.080 };
        let t = if motion { (now.saturating_duration_since(at).as_secs_f32() / duration).min(1.0) } else { 1.0 };
        if !opening && t >= 1.0 {
            return None;
        }
        let target = if opening { 1.0 } else { 0.0 };
        Some(ChildFrame {
            id: start.id,
            opacity: start.opacity + (target - start.opacity) * t,
            offset_y: if opening { start.offset_y * (1.0 - t) } else { start.offset_y },
        })
    }
}

/// A small menu under `at`: a tree row per line, a tick before a ticked one; its lines' places.
pub fn menu(d: &mut DrawList, t: &Tokens, at: (f32, f32), w: f32, lines: &[&str], ticked: &[bool], pointer: (f32, f32)) -> Vec<Rect> {
    let lines = lines.iter().enumerate().map(|(i, &line)| (line, ticked.get(i).copied().unwrap_or(false)));
    choice_menu(d, t, at, w, lines, pointer)
}

pub fn choice_menu_height(t: &Tokens, len: usize) -> f32 {
    t.size.tree_row * len as f32 + 4.0
}

/// A compact menu of choices. Every row keeps its place in the caller's order.
pub fn choice_menu<'a>(d: &mut DrawList, t: &Tokens, at: (f32, f32), w: f32, lines: impl ExactSizeIterator<Item = (&'a str, bool)>, pointer: (f32, f32)) -> Vec<Rect> {
    let (h, px) = (t.size.tree_row, t.size.font);
    let halo = popover(d, t, Rect { x: at.0, y: at.1, w, h: choice_menu_height(t, lines.len()) }, t.size.radius);
    let mut out = Vec::with_capacity(lines.len());
    let inset = t.size.rem(1.14);
    for (i, (line, selected)) in lines.enumerate() {
        let r = Rect { x: at.0 + 2.0, y: at.1 + 2.0 + i as f32 * h, w: w - 4.0, h };
        let ink = menu_item(d, t, r, r.has(pointer.0, pointer.1), true, selected);
        let line = fit_sans(d, px, line, r.w - inset - t.size.rem(0.29));
        d.sans(r.x + inset, r.y + (h - px * 1.25) * 0.5, px, &line, ink);
        out.push(r);
    }
    d.restore_halo(halo);
    out
}

/// The kit treatment for a menu item whose content and hit rectangle are laid out by its caller.
pub fn menu_item(d: &mut DrawList, t: &Tokens, r: Rect, hovered: bool, enabled: bool, selected: bool) -> [f32; 4] {
    if enabled && hovered {
        let hover = t.kit("menu_item", "hover").ground.unwrap_or(t.color.hover);
        d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, hover);
    }
    if selected {
        let mark = t.kit("menu_item", "on").mark.unwrap_or(t.color.text);
        d.disc(r.x + t.size.rem(0.57), r.y + r.h * 0.5, t.size.rem(0.21), mark);
    }
    let (state, fallback) = if enabled { ("rest", t.color.text) } else { ("disabled", t.color.muted) };
    t.kit("menu_item", state).text.unwrap_or(fallback)
}

/// Inline choices in an existing popover, in the same places as its chips.
pub fn choice_chips(d: &mut DrawList, t: &Tokens, at: (f32, f32, f32), names: &[&str], selected: usize) -> Vec<Rect> {
    let (places, _) = chip_places(d, t, at, names);
    let px = t.size.label;
    for (i, (name, r)) in names.iter().zip(&places).enumerate() {
        let ink = menu_item(d, t, *r, false, true, selected == i);
        d.sans(r.x + t.size.pad * 1.75, r.y + (r.h - px * 1.25) * 0.5, px, name, ink);
    }
    places
}

/// a menu's or a popover's ground (the kit's `menu`: the surface see-through, its line) with the ink ring on what is
/// drawn over it; the halo before it, to put back when the popover is drawn
pub fn popover(d: &mut DrawList, t: &Tokens, r: Rect, radius: f32) -> ([f32; 4], usize) {
    let s = t.kit("menu", "rest");
    d.round_rect(r.x, r.y, r.w, r.h, radius, s.ground.unwrap_or(t.color.popover()));
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (radius, t.size.edge), b);
    }
    let before = d.halo_state();
    d.halo(t.color.ring());
    before
}

/// a line of a menu of actions: its words, whether it can be done now, whether it leaves for the browser
#[derive(Debug, Clone, PartialEq)]
pub struct Action<'a> {
    pub label: &'a str,
    pub enabled: bool,
    pub external: bool,
}

/// a menu of actions under `at`: one that cannot be done now is muted and takes no hover; its lines' places
pub fn actions(d: &mut DrawList, t: &Tokens, at: (f32, f32), w: f32, lines: &[Action], pointer: (f32, f32)) -> Vec<Rect> {
    marked_actions(d, t, at, w, lines, pointer, None)
}

/// An action menu with the current choice marked independently of pointer and keyboard focus.
pub fn marked_actions(d: &mut DrawList, t: &Tokens, at: (f32, f32), w: f32, lines: &[Action], pointer: (f32, f32), selected: Option<usize>) -> Vec<Rect> {
    let (h, px, pad) = (t.size.row, t.size.font, t.size.pad);
    let whole = h * lines.len() as f32 + pad;
    let halo = popover(d, t, Rect { x: at.0, y: at.1, w, h: whole }, t.size.radius * 2.0);
    let mut out = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let r = Rect { x: at.0 + pad * 0.5, y: at.1 + pad * 0.5 + i as f32 * h, w: w - pad, h };
        let ink = menu_item(d, t, r, r.has(pointer.0, pointer.1), line.enabled, selected == Some(i));
        let inset = if selected.is_some() { t.size.rem(1.14) } else { pad };
        let label = fit_sans(d, px, line.label, r.w - 3.0 * pad - px);
        d.sans(r.x + inset, r.y + (h - px * 1.25) * 0.5, px, &label, ink);
        if line.external {
            let s = px * 0.8;
            arrow_out(d, (r.x + r.w - pad - s, r.y + (h - s) * 0.5), s, ink);
        }
        out.push(r);
    }
    d.restore_halo(halo);
    out
}

/// a titled list of things that are on or off, in the look of `actions`: a dot before each one on; its lines' places
pub fn checks(d: &mut DrawList, t: &Tokens, at: (f32, f32), w: f32, title: &str, lines: &[(&str, bool)], pointer: (f32, f32)) -> Vec<Rect> {
    let (h, px, pad) = (t.size.row, t.size.font, t.size.pad);
    let whole = h * (lines.len() + 1) as f32 + pad;
    let halo = popover(d, t, Rect { x: at.0, y: at.1, w, h: whole }, t.size.radius * 2.0);
    label(d, t, at.0 + pad * 1.5, at.1 + pad * 0.5 + (h - t.size.label * 1.25) * 0.5, title, t.color.muted);
    let mut out = Vec::with_capacity(lines.len());
    for (i, &(line, on)) in lines.iter().enumerate() {
        let r = Rect { x: at.0 + pad * 0.5, y: at.1 + pad * 0.5 + (i + 1) as f32 * h, w: w - pad, h };
        if r.has(pointer.0, pointer.1) {
            d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, t.color.hover);
        }
        if on {
            d.disc(r.x + pad * 1.5, r.y + h * 0.5, t.size.rem(0.21), t.kit("menu_item", "on").mark.unwrap_or(t.color.text));
        }
        let line = fit_sans(d, px, line, r.w - 4.0 * pad);
        d.sans(r.x + pad * 3.0, r.y + (h - px * 1.25) * 0.5, px, &line, t.color.text);
        out.push(r);
    }
    d.restore_halo(halo);
    out
}

/// a lone icon you press, round, its ground showing under the pointer; its place
pub fn icon_button(d: &mut DrawList, t: &Tokens, at: Rect, name: &'static str, color: [f32; 4], pointer: (f32, f32)) -> Rect {
    if at.has(pointer.0, pointer.1) {
        d.round_rect(at.x, at.y, at.w, at.h, at.h.min(at.w) * 0.5, t.kit("icon_button", "hover").ground.unwrap_or(t.color.hover));
    }
    let size = at.h * 0.6;
    d.icon(at.x + (at.w - size) * 0.5, at.y + (at.h - size) * 0.5, size, name, color);
    at
}

/// an icon button in a state of the kit's `icon_button` (rest · hover · on · disabled · alone · dot): round; its place
pub fn icon_button_in(d: &mut DrawList, t: &Tokens, at: Rect, name: &'static str, state: &str) -> Rect {
    let s = t.kit("icon_button", state);
    let r = at.h.min(at.w) * 0.5;
    if let Some(g) = s.ground {
        d.round_rect(at.x, at.y, at.w, at.h, r, s.faded(g));
    }
    if let Some(b) = s.border {
        d.outline(at.x, at.y, at.w, at.h, (r, t.size.edge), s.faded(b));
    }
    let size = at.h * 0.6;
    d.icon(at.x + (at.w - size) * 0.5, at.y + (at.h - size) * 0.5, size, name, s.faded(s.text.unwrap_or(t.color.text)));
    if let Some(m) = s.mark {
        d.disc(at.x + at.w * 0.78, at.y + at.h * 0.22, at.h * 0.1, m);
    }
    at
}

/// the keyboard focus round `r`: a ring in the text colour (the kit's `focus`), a step out
pub fn focus_ring(d: &mut DrawList, t: &Tokens, r: Rect, radius: f32) {
    if let Some(c) = t.kit("focus", "rest").ring {
        d.outline(r.x - 2.0, r.y - 2.0, r.w + 4.0, r.h + 4.0, (radius + 2.0, 1.5), c);
    }
}

/// a tab's ground and border in a state of the kit's `tab` (rest · hover · on · dragged · disabled): none at rest, a
/// rounded border on hover and while dragged; the ink its words take
pub fn tab_frame(d: &mut DrawList, t: &Tokens, r: Rect, radius: f32, state: &str) -> [f32; 4] {
    let s = t.kit("tab", state);
    if let Some(g) = s.ground {
        d.round_rect(r.x, r.y, r.w, r.h, radius, g);
    }
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (radius, t.size.edge), b);
    }
    s.faded(s.text.unwrap_or(t.color.muted))
}

/// a tab with words (an item's tab, the workspace row, a panel's tab): its frame, its icon, its label; its place
pub fn pill_tab(d: &mut DrawList, t: &Tokens, (x, y, h): (f32, f32, f32), icon: Option<&'static str>, label: &str, state: &str) -> Rect {
    let (px, pad) = (t.size.font, t.size.pad);
    let is = t.size.rem(1.0);
    let w = pad * 2.0 + icon.map_or(0.0, |_| is + pad * 0.6) + d.sans_width(px, label);
    let r = Rect { x, y, w, h };
    let ink = tab_frame(d, t, r, h * 0.5, state);
    let mut cx = x + pad;
    if let Some(i) = icon {
        d.icon(cx, y + (h - is) * 0.5, is, i, ink);
        cx += is + pad * 0.6;
    }
    d.sans(cx, y + (h - px * 1.25) * 0.5, px, label, ink);
    r
}

/// how wide the kit's button draws `text`
pub fn button_width(d: &DrawList, t: &Tokens, text: &str) -> f32 {
    d.sans_width(t.size.font, text) + t.size.pad * 3.0
}

/// a button with words in a state: `kind` the kit's `button_plain` (framed) or `button_quiet` (words only), a state of
/// it (rest · hover · on · disabled · destroy); its place
pub fn button(d: &mut DrawList, t: &Tokens, (x, y, h): (f32, f32, f32), text: &str, kind: &str, state: &str) -> Rect {
    let px = t.size.font;
    let r = Rect { x, y, w: button_width(d, t, text), h };
    let s = t.kit(kind, state);
    if let Some(g) = s.ground {
        d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, s.faded(g));
    }
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (t.size.radius, t.size.edge), s.faded(b));
    }
    d.sans(r.x + t.size.pad * 1.5, r.y + (h - px * 1.25) * 0.5, px, text, s.faded(s.text.unwrap_or(t.color.text)));
    r
}

/// the badge (a chip) in a state of the kit's `chip` (rest · hover · on · disabled · ok · warning · error): small, round,
/// line and words; its place
pub fn chip_in(d: &mut DrawList, t: &Tokens, (x, y): (f32, f32), text: &str, state: &str) -> Rect {
    let px = t.size.label;
    let h = t.size.tree_row - 8.0 * t.size.edge;
    let r = Rect { x, y, w: d.sans_width(px, text) + t.size.pad * 2.5, h };
    paint_chip(d, t, r, (px, t.size.pad * 1.25), text, state);
    r
}

fn paint_chip(d: &mut DrawList, t: &Tokens, r: Rect, (px, pad): (f32, f32), text: &str, state: &str) {
    let s = t.kit("chip", state);
    let radius = r.h * 0.5;
    if let Some(g) = s.ground {
        d.round_rect(r.x, r.y, r.w, r.h, radius, s.faded(g));
    }
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (radius, t.size.edge), s.faded(b));
    }
    d.sans(r.x + pad, r.y + (r.h - px * 1.25) * 0.5, px, text, s.faded(s.text.unwrap_or(t.color.muted)));
}

/// a field in a state: `kind` the kit's `field` (boxed: a value in a form, a search) or `select_quiet` (a filter or a
/// sort: no box at rest); a chevron when it chooses; its place
pub fn field(d: &mut DrawList, t: &Tokens, r: Rect, text: &str, (kind, state): (&str, &str), chooses: bool) -> Rect {
    let s = t.kit(kind, state);
    let radius = if kind == "select_quiet" { r.h * 0.5 } else { t.size.radius };
    if let Some(g) = s.ground {
        d.round_rect(r.x, r.y, r.w, r.h, radius, s.faded(g));
    }
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (radius, t.size.edge), s.faded(b));
    }
    let px = t.size.font;
    let room = r.w - t.size.pad * 2.0 - if chooses { px } else { 0.0 };
    d.sans(r.x + t.size.pad, r.y + (r.h - px * 1.25) * 0.5, px, &fit_sans(d, px, text, room), s.faded(s.text.unwrap_or(t.color.text)));
    if chooses {
        let c = px * 0.8;
        d.icon(r.x + r.w - t.size.pad - c, r.y + (r.h - c) * 0.5, c, if state == "on" { "up" } else { "down" }, s.faded(s.mark.unwrap_or(t.color.muted)));
    }
    r
}

/// a field's outline alone, its ground the panel's: a line of values in a floating panel, where a row of control grounds
/// reads grey by day (H11); the states are the kit's `field`
pub fn field_frame(d: &mut DrawList, t: &Tokens, r: Rect, state: &str) {
    let s = t.kit("field", state);
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (t.size.radius, t.size.edge), s.faded(b));
    }
}

/// a small labelled meter of how much of something is in use (0..1), its held peak a tick; the width it took
pub fn meter(d: &mut DrawList, t: &Tokens, x: f32, y: f32, name: &str, value: f32, peak: f32) -> f32 {
    let (bar, thick) = (t.size.rem(2.9), t.size.rem(0.43));
    let lw = label(d, t, x, y + (t.size.small - t.size.label) * 0.6, name, t.color.muted) + t.size.rem(0.36);
    let v = value.clamp(0.0, 1.0);
    let by = y + t.size.small * 0.35;
    d.round_rect(x + lw, by, bar, thick, thick * 0.5, t.color.within);
    if v > 0.01 {
        d.round_rect(x + lw, by, (bar * v).max(thick), thick, thick * 0.5, if v > 0.85 { t.color.danger } else { t.color.muted });
    }
    let p = peak.clamp(0.0, 1.0);
    if p > v + 0.01 {
        let w = t.size.rem(0.12);
        d.round_rect(x + lw + ((bar - w) * p), by, w, thick, 0.0, if p > 0.85 { t.color.danger } else { t.color.text });
    }
    lw + bar
}

/// a row that shows a value: label left, value in its place; moves `y` on
pub fn row(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, label: &str, value: &str) {
    let font = t.size.font;
    let at = *y + (t.size.tree_row - font * 1.25) * 0.5;
    d.sans(area.x, at, font, label, t.color.muted);
    let column = (area.w * 0.42).min(96.0);
    let value = fit_face(d, Font::Mono, font, value, area.w - column);
    d.text(area.x + column, at, font, &value, t.color.text);
    *y += t.size.tree_row;
}

/// a vertical level, filled from the bottom to `position` (0..1) on a gradient: green to `ok`, through amber to `hot`, red above
pub fn level(d: &mut DrawList, t: &Tokens, r: Rect, position: f32, ok: f32, hot: f32) {
    const SLICES: usize = 32;
    let mix = |a: [f32; 4], b: [f32; 4], k: f32| [a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k, a[2] + (b[2] - a[2]) * k, 1.0];
    d.round_rect(r.x, r.y, r.w, r.h, 2.0, t.color.surface_head);
    let top = position.clamp(0.0, 1.0);
    let slice = r.h / SLICES as f32;
    for i in 0..SLICES {
        let at = i as f32 / SLICES as f32;
        if at >= top {
            break;
        }
        let color = if at < ok {
            t.color.go
        } else if at < hot {
            mix(t.color.go, t.color.warn, (at - ok) / (hot - ok).max(1e-3))
        } else {
            mix(t.color.warn, t.color.stop, ((at - hot) / (1.0 - hot).max(1e-3)).min(1.0))
        };
        let h = slice.min((top - at) * r.h);
        // a little over the next slice: their edges would show between them
        d.rect(r.x, r.y + r.h - (at * r.h) - h, r.w, h + 0.75, color);
    }
}

/// Where a fader landed: its track (the whole travel, what a press takes) and its handle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fader {
    pub track: Rect,
    pub handle: Rect,
}

/// A fader in the hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaderGrip {
    track: Rect,
    /// the pointer below the handle's middle
    grab: f32,
}

impl Fader {
    /// The kit's one rule for a fader, the scrollbar's (floats.rs): a press anywhere on the track puts the handle on the
    /// pointer and the drag goes on from there; a press at the handle's height picks it up where it is, without a jump.
    /// A knob or a number field has no track and drags relative. The grip, and the fraction the press jumped to.
    pub fn press(&self, y: f32) -> (FaderGrip, Option<f32>) {
        let middle = self.handle.y + self.handle.h * 0.5;
        let held = (y - middle).abs() <= self.handle.h * 0.5;
        let grip = FaderGrip { track: self.track, grab: if held { y - middle } else { 0.0 } };
        (grip, (!held).then(|| grip.at(y)))
    }
}

impl FaderGrip {
    /// the fraction (0..1 from the bottom) with the pointer at `y`, held to the track's ends
    pub fn at(&self, y: f32) -> f32 {
        (1.0 - (y - self.grab - self.track.y) / self.track.h.max(f32::EPSILON)).clamp(0.0, 1.0)
    }
}

/// A fader as a triangle in the column `r` at `fraction` (0..1), right of a meter `beside` wide on the same scale: the
/// meter is part of its track.
pub fn fader(d: &mut DrawList, t: &Tokens, r: Rect, beside: f32, fraction: f32, hot: bool) -> Fader {
    let size = t.size.rem(0.93);
    let y = r.y + r.h * (1.0 - fraction.clamp(0.0, 1.0));
    let handle = Rect { x: r.x - 1.0, y: y - size * 0.5, w: size, h: size };
    d.icon(handle.x, handle.y, size, "left-fill", if hot { t.color.text } else { t.color.muted });
    Fader { track: Rect { x: r.x - beside, w: r.w + beside, ..r }, handle }
}

/// a small button that is on or off; its place
pub fn toggle(d: &mut DrawList, t: &Tokens, r: Rect, label: &str, on: bool) -> Rect {
    d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, if on { t.color.danger } else { t.color.control });
    let w = d.sans_width(t.size.small, label);
    d.sans(r.x + (r.w - w) * 0.5, r.y + (r.h - t.size.small * 1.25) * 0.5, t.size.small, label, if on { t.color.bright } else { t.color.muted });
    r
}

/// a switch: a round track, its knob right and the track the pressed fill when on (the kit's `toggle`); its place
pub fn switch(d: &mut DrawList, t: &Tokens, r: Rect, on: bool) -> Rect {
    switch_in(d, t, r, on, if on { "on" } else { "off" })
}

/// the switch in a state of the kit's `toggle` (off · hover · on · disabled)
pub fn switch_in(d: &mut DrawList, t: &Tokens, r: Rect, on: bool, state: &str) -> Rect {
    let s = t.kit("toggle", state);
    if let Some(g) = s.ground {
        d.round_rect(r.x, r.y, r.w, r.h, r.h * 0.5, s.faded(g));
    }
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (r.h * 0.5, t.size.edge), s.faded(b));
    }
    let k = r.h * 0.38;
    let cx = if on { r.x + r.w - r.h * 0.5 } else { r.x + r.h * 0.5 };
    d.disc(cx, r.y + r.h * 0.5, k, s.faded(s.knob.unwrap_or(t.color.muted)));
    r
}

/// A knob in `r`: a ring of 270° open at the bottom, filled clockwise to `fraction` (0..1), its value inside and its label
/// under it; `None` = an empty knob place (a page's unused slot), a faint ring only. The place a drag takes.
pub fn knob(d: &mut DrawList, t: &Tokens, r: Rect, label: &str, value: Option<(&str, f32)>, hot: bool) -> Rect {
    let small = t.size.small;
    let radius = ((r.h - small * 1.6) * 0.5).min(r.w * 0.5 - 2.0).max(4.0) * 0.86;
    let (cx, cy) = (r.x + r.w * 0.5, r.y + radius / 0.86);
    let Some((text, fraction)) = value else {
        d.ring(cx, cy, radius, t.color.line);
        return r;
    };
    knob_ring(d, t, (cx, cy), radius, fraction, hot);
    let shown = fit_sans(d, small, text, radius * 1.7);
    d.sans(cx - d.sans_width(small, &shown) * 0.5, cy - small * 0.62, small, &shown, t.color.text);
    let name = fit_sans(d, small, label, r.w - 2.0);
    d.sans(cx - d.sans_width(small, &name) * 0.5, r.y + r.h - small * 1.3, small, &name, if hot { t.color.text } else { t.color.muted });
    r
}

/// The same knob ring in an inline row whose label sits beside it.
pub fn inline_knob(d: &mut DrawList, t: &Tokens, r: Rect, fraction: f32, hot: bool) {
    knob_ring(d, t, (r.x + r.w * 0.5, r.y + r.h * 0.5), r.w.min(r.h) * 0.4, fraction, hot);
}

fn knob_ring(d: &mut DrawList, t: &Tokens, (cx, cy): (f32, f32), radius: f32, fraction: f32, hot: bool) {
    const SEGMENTS: usize = 36;
    let thick = (radius * 0.16).clamp(1.0, 4.0);
    let at = |k: f32| {
        let a = std::f32::consts::PI * (0.75 + 1.5 * k);
        (cx + radius * a.cos(), cy + radius * a.sin())
    };
    let arc = |d: &mut DrawList, to: f32, color: [f32; 4]| {
        let n = ((SEGMENTS as f32 * to).ceil() as usize).max(1);
        for i in 0..n {
            d.segment(at(to * i as f32 / n as f32), at(to * (i + 1) as f32 / n as f32), thick, color);
        }
    };
    arc(d, 1.0, t.color.within);
    let f = fraction.clamp(0.0, 1.0);
    if f > 0.0 {
        arc(d, f, if hot { t.color.bright } else { t.color.text });
    }
    let (x, y) = at(f);
    d.disc(x, y, thick * 0.9, t.color.text);
}

/// A read-only level meter without a label or peak marker.
pub fn level_bar(d: &mut DrawList, t: &Tokens, r: Rect, fraction: f32, ink: [f32; 4]) {
    let radius = r.h * 0.5;
    d.round_rect(r.x, r.y, r.w, r.h, radius, t.color.within);
    if fraction > 0.0 {
        d.round_rect(r.x, r.y, (r.w * fraction.min(1.0)).max(r.h), r.h, radius, ink);
    }
}

/// a section's head: its label; the height it took
pub fn section(d: &mut DrawList, t: &Tokens, x: f32, y: f32, w: f32, label: &str, first: bool) -> f32 {
    if !first {
        d.rect(x, y, w, t.size.edge, t.color.line);
    }
    self::label(d, t, x, y + t.size.pad, label, t.color.muted);
    t.size.row
}

/// a labelled row whose field is a number you drag: filled to `fraction` (0..1); the field's place
pub fn scrub(d: &mut DrawList, t: &Tokens, at: Rect, label: &str, value: &str, fraction: f32, hot: bool) -> Rect {
    let Rect { x, y, w, .. } = at;
    let (font, row) = (t.size.font, t.size.row);
    let label_w = (w * 0.42).min(96.0);
    let field = Rect { x: x + label_w, y: y + 1.0, w: w - label_w, h: row - 3.0 };
    d.sans(x, y + (row - font * 1.25) * 0.5, font, label, t.color.muted);
    d.round_rect(field.x, field.y, field.w, field.h, t.size.radius, t.color.control);
    d.outline(field.x, field.y, field.w, field.h, (t.size.radius, t.size.edge), t.color.line);
    let filled = field.w * fraction.clamp(0.0, 1.0);
    if filled >= 1.0 {
        d.round_rect(field.x, field.y, filled.max(2.0 * t.size.radius), field.h, t.size.radius, if hot { t.color.selected } else { t.color.within });
    }
    d.text(field.x + 8.0, y + (row - font * 1.25) * 0.5, font, value, t.color.text);
    field
}

/// the way down a tree: every step a pill, the last one on; their places, whatever the depth
pub fn breadcrumb(d: &mut DrawList, t: &Tokens, x: f32, y: f32, path: &[String]) -> Vec<Rect> {
    breadcrumb_rounded(d, t, (x, y, t.size.row - 4.0), path, t.size.radius)
}

/// the same `h` high, the last step rounded by `radius` (see `pills_rounded`)
pub fn breadcrumb_rounded(d: &mut DrawList, t: &Tokens, (x, y, h): (f32, f32, f32), path: &[String], radius: f32) -> Vec<Rect> {
    let px = t.size.font;
    let mut cx = x;
    let mut out = Vec::with_capacity(path.len());
    for (i, step) in path.iter().enumerate() {
        if i > 0 {
            d.icon(cx + 1.0, y + (h - 12.0) * 0.5, 12.0, "next", t.color.muted);
            cx += 14.0;
        }
        let w = d.sans_width(px, step) + 2.0 * t.size.pad;
        let last = i + 1 == path.len();
        if last {
            d.round_rect(cx, y, w, h, radius, t.color.pressed);
        }
        d.sans(cx + t.size.pad, y + (h - px * 1.25) * 0.5, px, step, if last { t.color.pressed_text } else { t.color.muted });
        out.push(Rect { x: cx, y, w, h });
        cx += w;
    }
    out
}

/// one row of a tree
#[derive(Debug, Clone, PartialEq)]
pub struct TreeRow {
    pub depth: usize,
    pub label: String,
    pub detail: String,
    pub icon: &'static str,
    /// has children: are they shown
    pub open: Option<bool>,
    pub selected: bool,
}

/// a list row's ground in a state of the kit's `list_row` (rest · hover · selected · dragged · disabled), see-through or
/// the pressed fill, rounded by the kit's radius; the ink its words take
pub fn list_row(d: &mut DrawList, t: &Tokens, r: Rect, state: &str) -> [f32; 4] {
    let s = t.kit("list_row", state);
    if let Some(g) = s.ground {
        d.round_rect(r.x, r.y, r.w, r.h, t.size.radius, s.faded(g));
    }
    if let Some(b) = s.border {
        d.outline(r.x, r.y, r.w, r.h, (t.size.radius, t.size.edge), s.faded(b));
    }
    s.faded(s.text.unwrap_or(t.color.text))
}

/// Which rows a tree filter leaves (`rows` and `matched` are parallel, in the tree's drawn order): the matched rows
/// and every ancestor needed to read them.
pub fn kept_rows_with_ancestors(rows: &[TreeRow], matched: &[bool]) -> Vec<bool> {
    let mut keep = vec![false; rows.len()];
    for (i, m) in matched.iter().enumerate() {
        if !m {
            continue;
        }
        keep[i] = true;
        let mut depth = rows[i].depth;
        for j in (0..i).rev() {
            if rows[j].depth >= depth {
                continue;
            }
            keep[j] = true;
            depth = rows[j].depth;
            if depth == 0 {
                break;
            }
        }
    }
    keep
}

/// an outliner; the rows' places
pub fn tree(d: &mut DrawList, t: &Tokens, x: f32, y: f32, w: f32, rows: &[TreeRow], pointer: (f32, f32)) -> Vec<Rect> {
    let (h, px) = (t.size.tree_row, t.size.font);
    let mut out = Vec::with_capacity(rows.len());
    for (i, row) in rows.iter().enumerate() {
        let r = Rect { x, y: y + i as f32 * h, w, h };
        let ink = list_row(d, t, r, if row.selected { "selected" } else if r.has(pointer.0, pointer.1) { "hover" } else { "rest" });
        let quiet = if row.selected { ink } else { t.color.muted };
        let cx = x + 4.0 + row.depth as f32 * 14.0;
        if let Some(open) = row.open {
            d.icon(cx, r.y + (h - 12.0) * 0.5, 12.0, if open { "down" } else { "next" }, quiet);
        }
        d.icon(cx + 14.0, r.y + (h - 13.0) * 0.5, 13.0, row.icon, quiet);
        let text_y = r.y + (h - px * 1.25) * 0.5;
        let dw = label_width(d, t, &row.detail);
        let room = x + w - dw - 16.0 - (cx + 32.0);
        let shown = fit_sans(d, px, &row.label, room);
        d.sans(cx + 32.0, text_y, px, &shown, ink);
        label(d, t, x + w - dw - 8.0, r.y + (h - t.size.label * 1.25) * 0.5, &row.detail, quiet);
        out.push(r);
    }
    out
}

/// one entry of a tree footer filter. `active` says whether picking it narrows the tree (`All` and the like are false);
/// the entries and their order stay the host's, the kit keeps no list of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeFilterEntry<'a> {
    pub label: &'a str,
    pub active: bool,
}

/// a tree footer filter as its host has it: the entries, the picked one and whether its menu is open
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeFilter<'a> {
    pub entries: &'a [TreeFilterEntry<'a>],
    pub selected: usize,
    pub open: bool,
}

/// what a tree's actions footer shows: the plus (`add`) and, when the context has types to choose, its filter
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TreeActions<'a> {
    pub add: bool,
    pub filter: Option<TreeFilter<'a>>,
}

/// where a tree with its actions footer landed: its rows, the footer and its plus; with a filter, its button and the open
/// menu's choices (in the entries' order)
pub struct TreePlaces {
    pub rows: Vec<Rect>,
    pub footer: Rect,
    pub add: Rect,
    pub height: f32,
    pub filter_button: Option<Rect>,
    pub filter_choices: Vec<Rect>,
}

/// `text` as a small uppercase label in at most `room` pixels, an ellipsis where it is cut
fn fit_label(d: &DrawList, t: &Tokens, text: &str, room: f32) -> String {
    let text = text.to_uppercase();
    if label_width(d, t, &text) <= room {
        return text;
    }
    let mut out = String::new();
    for c in text.chars() {
        let next = format!("{out}{c}…");
        if label_width(d, t, &next) > room {
            break;
        }
        out.push(c);
    }
    if room > 0.0 {
        out.push('…');
    }
    out
}

/// an outliner with its actions footer: the plus alone, muted when nothing can be added at the picked level; `visible`
/// is the panel's viewport, so the footer stays at its foot however far the rows scroll
pub fn tree_with_footer(d: &mut DrawList, t: &Tokens, area: Rect, rows: &[TreeRow], visible: Rect, pointer: (f32, f32), add: bool) -> TreePlaces {
    tree_with_footer_filter(d, t, area, rows, visible, pointer, TreeActions { add, filter: None })
}

/// `tree_with_footer` with the footer's filter control. The host owns the entries, the picked one and the open state;
/// the filter's menu opens upward over the tree, its choices in the entries' order.
pub fn tree_with_footer_filter(d: &mut DrawList, t: &Tokens, area: Rect, rows: &[TreeRow], visible: Rect, pointer: (f32, f32), actions: TreeActions<'_>) -> TreePlaces {
    let (x, y, w) = (area.x, area.y, area.w);
    let places = tree(d, t, x, y, w, rows, pointer);
    let rows_h = rows.len() as f32 * t.size.tree_row;
    let foot_h = t.size.edge + t.size.row;
    let natural = y + rows_h;
    let bottom = visible.y + visible.h;
    let line_y = (bottom - foot_h).max(visible.y);
    let stuck = line_y < natural - 0.01;
    if stuck {
        let ground = t.kit("panel", "rest").ground.unwrap_or(t.color.panel());
        d.rect(x, line_y, w, foot_h, ground);
    }
    d.rect(x, line_y, w, t.size.edge, t.color.line);
    let footer = Rect { x, y: line_y + t.size.edge, w, h: t.size.row };
    let rows: Vec<Rect> = places
        .into_iter()
        .map(|r| Rect { h: r.h.min((line_y - r.y).max(0.0)), ..r })
        .collect();
    let side = footer.h - t.size.pad;
    let plus = Rect { x: x + t.size.pad * 0.5, y: footer.y + (footer.h - side) * 0.5, w: side, h: side };
    let state = if !actions.add { "disabled" } else if plus.has(pointer.0, pointer.1) { "hover" } else { "rest" };
    icon_button_in(d, t, plus, "plus", state);

    let mut filter_button = None;
    let mut filter_choices = Vec::new();
    if let Some(f) = actions.filter.filter(|f| !f.entries.is_empty()) {
        let picked = f.entries.get(f.selected);
        let active_entry = picked.filter(|entry| entry.active);
        let chevron = t.size.font * 0.7;
        let fixed = side + chevron + t.size.pad * 1.5;
        let room = (x + w - t.size.pad * 0.5 - (plus.x + plus.w + t.size.pad) - fixed).max(0.0);
        let shown = active_entry.map(|entry| fit_label(d, t, entry.label, room)).unwrap_or_default();
        let text_w = if shown.is_empty() { 0.0 } else { label_width(d, t, &shown) + t.size.pad * 0.5 };
        let control_w = fixed + text_w;
        let control = Rect { x: x + w - t.size.pad * 0.5 - control_w, y: plus.y, w: control_w, h: side };
        let state = if f.open { "on" } else if control.has(pointer.0, pointer.1) { "hover" } else { "rest" };
        let quiet = t.kit("select_quiet", state);
        let radius = control.h * 0.5;
        if let Some(g) = quiet.ground {
            d.round_rect(control.x, control.y, control.w, control.h, radius, quiet.faded(g));
        }
        if let Some(b) = quiet.border {
            d.outline(control.x, control.y, control.w, control.h, (radius, t.size.edge), quiet.faded(b));
        }
        let icon = Rect { x: control.x + 1.0, y: control.y + 1.0, w: control.h - 2.0, h: control.h - 2.0 };
        icon_button_in(d, t, icon, "filter", if active_entry.is_some() { "on" } else { "rest" });
        if !shown.is_empty() {
            label(d, t, icon.x + icon.w + t.size.pad * 0.5, footer.y + (footer.h - t.size.label * 1.25) * 0.5, &shown, quiet.faded(quiet.text.unwrap_or(t.color.text)));
        }
        d.icon(control.x + control.w - t.size.pad * 0.55 - chevron, control.y + (control.h - chevron) * 0.5, chevron, if f.open { "up" } else { "down" }, quiet.faded(quiet.mark.unwrap_or(t.color.muted)));
        filter_button = Some(control);
        if f.open {
            let menu_w = t.size.rem(11.0).min(footer.w - t.size.pad);
            let menu_h = choice_menu_height(t, f.entries.len());
            let menu_x = (control.x + control.w - menu_w).max(x + t.size.pad * 0.5);
            let menu_y = (footer.y - t.size.edge - menu_h - t.size.pad * 0.5).max(visible.y + t.size.pad * 0.5);
            let lines = f.entries.iter().enumerate().map(|(i, entry)| (entry.label, i == f.selected));
            filter_choices = choice_menu(d, t, (menu_x, menu_y), menu_w, lines, pointer);
        }
    }
    TreePlaces { rows, footer, add: plus, height: rows_h + foot_h, filter_button, filter_choices }
}

/// a region's edge you can drag: a hairline; hovered or held, a stronger line and a grip
pub fn edge(d: &mut DrawList, t: &Tokens, x: f32, y: f32, h: f32, hot: bool) {
    d.rect(x, y, t.size.edge, h, t.color.line);
    if hot {
        d.rect(x - 0.5, y, 2.0, h, t.color.muted);
        d.round_rect(x - 1.5, y + h * 0.5 - 12.0, 4.0, 24.0, 2.0, t.color.text);
    }
}

/// an empty slot: a dashed frame (`dash` long, as long a gap), `thick` wide
pub fn dashed(d: &mut DrawList, r: Rect, dash: f32, thick: f32, color: [f32; 4]) {
    let corners = [(r.x, r.y), (r.x + r.w, r.y), (r.x + r.w, r.y + r.h), (r.x, r.y + r.h), (r.x, r.y)];
    for e in corners.windows(2) {
        let ((ax, ay), (bx, by)) = (e[0], e[1]);
        let len = (bx - ax).abs() + (by - ay).abs();
        let n = (len / (dash * 2.0)).floor().max(1.0);
        let step = len / n;
        for k in 0..n as usize {
            let (s, f) = (k as f32 * step / len, (k as f32 * step + step * 0.5) / len);
            d.segment((ax + (bx - ax) * s, ay + (by - ay) * s), (ax + (bx - ax) * f, ay + (by - ay) * f), thick, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> DrawList {
        DrawList::new(0.6)
    }

    #[test]
    fn a_rows_value_is_cut_with_an_ellipsis_in_the_room_its_face_takes() {
        let (mut d, t) = (list(), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 220.0, h: 400.0 };
        let mut y = 0.0;
        row(&mut d, &t, area, &mut y, "Picture", "image:cat/second-shot-of-the-chapter.png");
        row(&mut d, &t, area, &mut y, "Camera", "close");
        let texts = d.texts();
        assert_eq!(texts[3], "close", "a value that fits stays whole");
        let cut = texts[1];
        assert!(cut.starts_with("image:cat/sec") && cut.ends_with('…'), "{cut}");
        let column = (area.w * 0.42).min(96.0);
        assert!(column + d.measure(Font::Mono, t.size.font, cut, 0.0) <= area.w, "the value ends inside the row: {cut}");
    }

    #[test]
    fn a_press_on_a_faders_track_puts_the_handle_there_and_the_drag_goes_on() {
        let (mut d, t) = (list(), Tokens::default());
        let f = fader(&mut d, &t, Rect { x: 20.0, y: 100.0, w: 14.0, h: 200.0 }, 9.0, 0.25, false);
        assert_eq!((f.track.x, f.track.w, f.track.y, f.track.h), (11.0, 23.0, 100.0, 200.0), "the meter beside it is its track");
        assert!((f.handle.y + f.handle.h * 0.5 - 250.0).abs() < 1e-3, "the handle sits at its fraction");
        assert!(f.track.has(12.0, 150.0) && !f.handle.has(12.0, 150.0), "on the meter, far from the handle");
        let (grip, jumped) = f.press(150.0);
        assert_eq!(jumped, Some(0.75));
        assert_eq!(grip.at(200.0), 0.5, "and follows the drag");
        assert_eq!((grip.at(50.0), grip.at(400.0)), (1.0, 0.0), "held to its ends");
    }

    #[test]
    fn a_press_on_a_faders_handle_picks_it_up_without_a_jump() {
        let (mut d, t) = (list(), Tokens::default());
        let f = fader(&mut d, &t, Rect { x: 20.0, y: 100.0, w: 14.0, h: 200.0 }, 9.0, 0.25, false);
        let (grip, jumped) = f.press(253.0);
        assert_eq!(jumped, None);
        assert!((grip.at(253.0) - 0.25).abs() < 1e-4, "where it was");
        assert!((grip.at(153.0) - 0.75).abs() < 1e-4, "the drag moves it by the pointer's way");
    }

    #[test]
    fn a_dashed_frame_has_dashes_on_every_side() {
        let mut d = list();
        dashed(&mut d, Rect { x: 0.0, y: 0.0, w: 80.0, h: 40.0 }, 5.0, 1.0, [1.0; 4]);
        assert_eq!(d.prims().len(), 8 + 4 + 8 + 4);
    }

    #[test]
    fn a_rect_knows_what_is_inside() {
        let r = Rect { x: 1.0, y: 1.0, w: 2.0, h: 2.0 };
        assert!(r.has(1.0, 2.9));
        assert!(!r.has(3.0, 2.0));
    }

    #[test]
    fn a_breadcrumb_has_a_cell_for_every_step_at_any_depth() {
        let t = Tokens::default();
        let path: Vec<String> = (0..9).map(|i| format!("level{i}")).collect();
        let cells = breadcrumb(&mut list(), &t, 0.0, 0.0, &path);
        assert_eq!(cells.len(), 9);
        assert!(cells.windows(2).all(|c| c[1].x >= c[0].x + c[0].w), "they do not overlap");
    }

    #[test]
    fn a_tree_row_is_where_it_says() {
        let t = Tokens::default();
        let row = |depth| TreeRow { depth, label: "x".into(), detail: String::new(), icon: "nodes", open: None, selected: false };
        let cells = tree(&mut list(), &t, 0.0, 10.0, 200.0, &[row(0), row(1), row(9)], (0.0, 0.0));
        assert_eq!(cells[2].y, 10.0 + 2.0 * t.size.tree_row);
    }

    #[test]
    fn a_tree_footer_is_under_the_rows_and_its_plus_alone() {
        let t = Tokens::default();
        let row = TreeRow { depth: 0, label: "x".into(), detail: String::new(), icon: "nodes", open: None, selected: false };
        let mut d = list();
        let whole = t.size.tree_row + t.size.edge + t.size.row;
        let visible = Rect { x: 0.0, y: 10.0, w: 200.0, h: whole };
        let laid = tree_with_footer(&mut d, &t, Rect { x: 0.0, y: 10.0, w: 200.0, h: 0.0 }, &[row], visible, (0.0, 0.0), true);
        assert_eq!(laid.rows.len(), 1);
        assert!((laid.footer.y - (10.0 + t.size.tree_row + t.size.edge)).abs() < 0.01, "directly under the row");
        assert!(laid.footer.has(laid.add.x + 1.0, laid.add.y + 1.0));
        assert_eq!(laid.height, whole);
        assert!(!d.texts().iter().any(|text| text.eq_ignore_ascii_case("add")), "the plus has no word");
    }

    #[test]
    fn a_tree_footer_filter_sits_at_the_right_and_names_the_active_entry() {
        let t = Tokens::default();
        let row = TreeRow { depth: 0, label: "x".into(), detail: String::new(), icon: "nodes", open: None, selected: false };
        let entries = [TreeFilterEntry { label: "All", active: false }, TreeFilterEntry { label: "Scene", active: true }];
        let visible = Rect { x: 0.0, y: 10.0, w: 240.0, h: t.size.tree_row + t.size.edge + t.size.row };
        let mut d = list();
        let laid = tree_with_footer_filter(&mut d, &t, Rect { x: 0.0, y: 10.0, w: 240.0, h: 0.0 }, &[row], visible, (0.0, 0.0), TreeActions { add: true, filter: Some(TreeFilter { entries: &entries, selected: 1, open: false }) });
        let button = laid.filter_button.expect("the host passed entries");
        assert!(button.x + button.w <= laid.footer.x + laid.footer.w, "inside the footer's right end");
        assert!(button.x > laid.add.x, "right of the plus");
        assert!(laid.filter_choices.is_empty(), "closed: no menu");
        assert!(d.texts().contains(&"SCENE"), "the active entry is named");
    }

    #[test]
    fn a_tree_footer_filter_menu_opens_upward_with_a_place_per_entry() {
        let t = Tokens::default();
        let rows = vec![TreeRow { depth: 0, label: "x".into(), detail: String::new(), icon: "nodes", open: None, selected: false }; 8];
        let entries = [TreeFilterEntry { label: "All", active: false }, TreeFilterEntry { label: "Scene", active: true }, TreeFilterEntry { label: "Node", active: true }];
        let visible = Rect { x: 0.0, y: 10.0, w: 240.0, h: 5.0 * t.size.tree_row };
        let mut d = list();
        let laid = tree_with_footer_filter(&mut d, &t, Rect { x: 0.0, y: 10.0, w: 240.0, h: 0.0 }, &rows, visible, (0.0, 0.0), TreeActions { add: true, filter: Some(TreeFilter { entries: &entries, selected: 0, open: true }) });
        assert_eq!(laid.filter_choices.len(), entries.len());
        assert!(laid.filter_choices.iter().all(|r| r.y + r.h <= laid.footer.y + 0.01), "upward over the rows, not over the footer");
        assert!(laid.filter_choices.windows(2).all(|r| (r[1].y - r[0].y - t.size.tree_row).abs() < 0.01), "one tree row each");
    }

    #[test]
    fn a_tree_footer_stays_at_the_panels_foot_when_the_tree_is_short() {
        let t = Tokens::default();
        let row = TreeRow { depth: 0, label: "x".into(), detail: String::new(), icon: "nodes", open: None, selected: false };
        let visible = Rect { x: 0.0, y: 10.0, w: 200.0, h: 6.0 * t.size.tree_row };
        let mut d = list();
        let laid = tree_with_footer(&mut d, &t, Rect { x: 0.0, y: 10.0, w: 200.0, h: 0.0 }, &[row], visible, (0.0, 0.0), true);
        assert!((laid.footer.y + laid.footer.h - (visible.y + visible.h)).abs() < 0.01, "unfilled room stays above the footer");
    }

    #[test]
    fn a_tree_footer_stays_at_the_panels_foot_over_scrolled_rows() {
        let t = Tokens::default();
        let row = TreeRow { depth: 0, label: "x".into(), detail: String::new(), icon: "nodes", open: None, selected: false };
        let rows = vec![row; 8];
        let visible = Rect { x: 0.0, y: 10.0, w: 200.0, h: 4.0 * t.size.tree_row };
        let foot = t.size.edge + t.size.row;
        let mut d = list();
        let laid = tree_with_footer(&mut d, &t, Rect { x: 0.0, y: 10.0, w: 200.0, h: 0.0 }, &rows, visible, (0.0, 0.0), true);
        assert!((laid.footer.y + laid.footer.h - (visible.y + visible.h)).abs() < 0.01, "pinned at the panel's foot");
        assert!(laid.footer.y < 10.0 + rows.len() as f32 * t.size.tree_row, "not pushed out with the rows");
        assert!(laid.rows.iter().all(|r| r.h <= 0.0 || r.y + r.h <= laid.footer.y - t.size.edge + 0.01), "the rows answer nowhere under it");
        let end_y = visible.y + visible.h - (rows.len() as f32 * t.size.tree_row + foot);
        let mut d = list();
        let end = tree_with_footer(&mut d, &t, Rect { x: 0.0, y: end_y, w: 200.0, h: 0.0 }, &rows, visible, (0.0, 0.0), true);
        assert!((end.footer.y - (end_y + rows.len() as f32 * t.size.tree_row + t.size.edge)).abs() < 0.01, "at the end it is the rows' own footer");
    }

    #[test]
    fn chips_wrap_at_the_width_and_stay_a_tree_row_high() {
        let t = Tokens::default();
        let names = ["guest", "member", "creator", "admin", "live", "approved deck"];
        let (cells, used) = chips(&mut list(), &t, (10.0, 0.0, 160.0), &names, &[true, false]);
        assert_eq!(cells.len(), names.len());
        assert!(cells.iter().all(|c| c.x >= 10.0 && c.x + c.w <= 170.0 && c.h <= t.size.tree_row), "{cells:?}");
        assert!(cells.windows(2).all(|c| c[1].y > c[0].y || c[1].x >= c[0].x + c[0].w), "they do not overlap");
        assert!(used > t.size.tree_row, "more than one line");
        assert_eq!(chips(&mut list(), &t, (0.0, 0.0, 100.0), &[], &[]).1, 0.0);
    }

    #[test]
    fn a_menu_line_is_a_tree_row() {
        let t = Tokens::default();
        let cells = menu(&mut list(), &t, (5.0, 100.0), 120.0, &["tenor", "no role", "lock"], &[true], (0.0, 0.0));
        assert_eq!(cells.len(), 3);
        assert!((cells[2].y - cells[1].y - t.size.tree_row).abs() < 1e-3);
        assert!(cells[0].has(20.0, 110.0));
    }

    #[test]
    fn a_compact_menu_fits_its_choice_at_the_largest_ui_size() {
        use crate::base::tokens::{Theme, BASE_RANGE};

        let t = Tokens::new(Theme::Night, BASE_RANGE.1);
        let mut d = list();
        let cells = choice_menu(&mut d, &t, (0.0, 0.0), 180.0, [("A long role name", true)].into_iter(), (0.0, 0.0));
        let texts = d.texts();
        assert!(texts[0].ends_with('…'));
        assert!(t.size.rem(1.14) + d.sans_width(t.size.font, texts[0]) < cells[0].w);
    }

    #[test]
    fn an_action_that_cannot_be_done_takes_no_hover() {
        let t = Tokens::default();
        let mut d = list();
        let lines = [Action { label: "Open", enabled: true, external: false }, Action { label: "Account", enabled: false, external: true }];
        let cells = actions(&mut d, &t, (0.0, 0.0), 200.0, &lines, (20.0, 20.0 + t.size.row));
        assert_eq!(cells.len(), 2);
        assert!(cells[1].has(20.0, 20.0 + t.size.row));
        let hover = d.prims().iter().filter(|p| matches!(p, crate::base::draw::Prim::Rect { color, .. } if *color == t.color.hover)).count();
        assert_eq!(hover, 0, "the pointer is on the muted line");
    }

    #[test]
    fn a_check_list_puts_its_lines_under_the_title_and_dots_the_ones_on() {
        let t = Tokens::default();
        let mut d = list();
        let cells = checks(&mut d, &t, (0.0, 0.0), 200.0, "PANELS", &[("Info", false), ("Mixer", true)], (0.0, 0.0));
        assert_eq!(cells.len(), 2);
        assert!(cells[0].y >= t.size.row, "under the title");
        assert!((cells[1].y - cells[0].y - t.size.row).abs() < 1e-3);
        let dots = d.prims().iter().filter(|p| matches!(p, crate::base::draw::Prim::Rect { color, .. } if *color == t.color.text)).count();
        assert_eq!(dots, 1, "one is on");
    }

    #[test]
    fn a_long_text_is_cut_with_an_ellipsis() {
        assert_eq!(fit("tokens.toml", 7), "tokens…");
        assert_eq!(fit("short", 7), "short");
        assert_eq!(fit("äöü", 3), "äöü");
        assert_eq!(fit("anything", 0), "");
    }

    #[test]
    fn a_chip_stays_inside() {
        let t = Tokens::default();
        let mut d = list();
        chip(&mut d, &t, (990.0, 0.0), 1000.0, "a long sentence", false);
        let crate::base::draw::Prim::Rect { x, w, .. } = d.prims()[0] else { panic!("a strip") };
        assert!(x + w <= 1000.0);
    }
}
