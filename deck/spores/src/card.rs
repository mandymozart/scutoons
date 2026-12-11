//! One spore as a card: head and body share one border, the whole border thin in the kind's colour, the
//! head faintly tinted with the kind's icon, the name, the kind's word and the fold; the pins one row each on the card's
//! edge in their signal's colour, a held value in mono beside its label. Folded, the card is its head alone.
use crate::paint::{faded, main_colour, sans_fit, Cam};
use crate::Seen;
use deck_kit::base::draw::DrawList;
use deck_kit::base::graph::{Direction, Node, Placed};
use deck_kit::base::signal::SignalTable;
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::colour::{self, Rgb};
use deck_kit::editor::controls::{self, Rect};
use deck_kit::editor::icons;
use protocol::spore_network::{Control, Direction as Side, InterfaceItem};

pub struct FaceRow<'a> {
    pub item: &'a InterfaceItem,
    pub item_index: usize,
    pub control: Option<Control>,
    pub pin: Option<(Side, usize)>,
    /// Frame's or Render's look: a text the host may set, drawn and pressed as one
    pub text_edit: bool,
}

/// what a row of a spore's face answers to
pub enum FaceHit {
    Control(usize, Control),
    Text(usize),
}

/// how strong the kind's colour is: in the border, the head's tint, the line under the head
const BORDER: f32 = 0.55;
const BORDER_FAR: f32 = 0.35;
const TINT: f32 = 0.09;
const DIVIDE: f32 = 0.22;

/// what a node's paint left to press: its body and its fold
pub struct Boxed {
    pub body: Rect,
    pub fold: Option<Rect>,
    pub editor: Option<Rect>,
    pub more: Option<Rect>,
    pub play: Option<Rect>,
    pub controls: Vec<(Rect, FaceHit)>,
}

pub struct Card<'a> {
    pub node: &'a Node,
    pub placed: &'a Placed,
    pub tint: Option<Rgb>,
    pub playable: bool,
    pub enterable: bool,
    pub openable: bool,
    /// the head shows the node's detail instead of its kind's word (a wildcard's "here: …", #1176)
    pub worded: bool,
    /// the fact a stored spore says where its driver is not ("not running here"); it never disables editing
    pub not_running: Option<&'static str>,
    pub problem_rows: usize,
    pub has_footer: bool,
    pub face: &'a [FaceRow<'a>],
}

/// One node (`tint`: a folded group's colour instead of its kind's): its outline in its kind's colour, whole under the
/// pointer; selected the text colour round the whole card, its ground the panel's as at rest (H11: by day a selected
/// ground reads grey); focused a flash and a skeleton shimmer.
pub fn card(d: &mut DrawList, t: &Tokens, spec: Card<'_>, cam: &Cam, v: &dyn Seen) -> Boxed {
    let Card { node: n, placed: p, tint, playable, problem_rows, has_footer, face, .. } = spec;
    let z = cam.view.zoom;
    let body = cam.rect(p.rect);
    let (o, w, h) = ((body.x, body.y), body.w, body.h);
    let radius = t.size.radius * 1.5 * z;
    let kind = tint.map_or_else(|| main_colour(t, n), |c| colour::rgba(c, 1.0));
    let head = if n.collapsed { h } else { t.size.rem(2.0) * z };
    let (selected, hovered) = (v.selected(&n.id), v.hovered(&n.id));
    d.round_rect(o.0, o.1, w, h, radius, t.color.panel());
    // the head's tint, its top corners the card's: drawn whole and clipped at the head's foot
    let before = d.current_clip();
    let head_box = Rect { x: o.0, y: o.1, w, h: head };
    d.clip(Some(before.map_or(head_box, |c| meet(c, head_box))));
    d.round_rect(o.0, o.1, w, head + radius, radius, faded(kind, TINT));
    d.clip(before);
    if !n.collapsed {
        d.rect(o.0, o.1 + head, w, 1.0, faded(kind, DIVIDE));
    }
    let edge = if selected {
        t.color.text
    } else if hovered {
        kind
    } else {
        faded(kind, if n.far { BORDER_FAR } else { BORDER })
    };
    if n.far && !selected && !hovered {
        // a far spore's outline is dashed (SPORES-FACES point 6)
        controls::dashed(d, Rect { x: o.0, y: o.1, w, h }, 4.0 * z, t.size.edge, edge);
    } else {
        d.outline(o.0, o.1, w, h, (radius, if selected { 1.5 } else { 1.0 }), edge);
    }
    let (fold, editor, more) = head_line(d, t, &spec, (o, w, head), kind, z);
    let footer = if has_footer { t.size.rem(2.0) * z } else { 0.0 };
    preview(d, t, n, (o, w, h - footer - problem_rows as f32 * t.size.rem(2.0) * z), z, v);
    pins(d, t, n, p, cam, w, face);
    let controls = if n.collapsed { Vec::new() } else { face_rows(d, t, n, body, cam, face, v) };
    if let Some(a) = v.flashing(&n.id) {
        flash(d, t, (o, w, h), radius, kind, a);
    }
    let play = (playable && z >= 0.3).then_some(Rect { x: o.0, y: o.1, w: (2.0 * t.size.pad + t.size.font * 1.1) * z, h: head });
    Boxed { body, fold, editor, more, play, controls }
}

/// where two rectangles overlap (none: an empty one)
fn meet(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    Rect { x, y, w: ((a.x + a.w).min(b.x + b.w) - x).max(0.0), h: ((a.y + a.h).min(b.y + b.h) - y).max(0.0) }
}

/// the head: the kind's icon, the name (cut with an ellipsis), the kind's word small, the fold at its end, the … of a
/// spore with an inside before it; the places of the fold, the editor and the …
fn head_line(d: &mut DrawList, t: &Tokens, card: &Card<'_>, (o, w, head): ((f32, f32), f32, f32), kind: [f32; 4], z: f32) -> (Option<Rect>, Option<Rect>, Option<Rect>) {
    let n = card.node;
    let (font, small, pad) = (t.size.font * z, t.size.small * z, t.size.pad * z);
    let fs = (12.0 * z).clamp(9.0, 18.0);
    let fold = (z >= 0.45).then_some(Rect { x: o.0 + w - pad - fs, y: o.1 + (head - fs) * 0.5, w: fs, h: fs });
    if let Some(f) = fold {
        d.icon(f.x, f.y, f.w, if n.collapsed { "next" } else { "down" }, t.color.muted);
    }
    if z < 0.3 {
        return (fold, None, None);
    }
    let is = font * 1.1;
    d.icon(o.0 + pad, o.1 + (head - is) * 0.5, is, if card.playable { "play" } else { icons::of_kind(n.kind) }, kind);
    let x = o.0 + pad + is + pad * 0.7;
    let mut end = fold.map_or(o.0 + w - pad, |f| f.x - pad * 0.6);
    let more = card.enterable.then(|| {
        end -= fs;
        let r = Rect { x: end, y: o.1 + (head - fs) * 0.5, w: fs, h: fs };
        d.icon(r.x, r.y, fs, "more-horizontal", t.color.muted);
        end -= pad * 0.6;
        r
    });
    let editor = card.openable.then(|| {
        end -= fs;
        let r = Rect { x: end, y: o.1 + (head - fs) * 0.5, w: fs, h: fs };
        d.icon(r.x, r.y, fs, "window-restore", t.color.text);
        end -= pad * 0.6;
        r
    });
    // a stored spore whose driver is not here says so; a far spore whose source cannot be reached says that instead
    let word = if let Some(note) = card.not_running {
        note
    } else if n.far && n.detail.contains(crate::menu::UNREACHABLE) {
        "source unreachable"
    } else if (card.openable || card.playable || card.worded) && !n.detail.is_empty() {
        &n.detail
    } else {
        n.kind
    };
    let word_w = d.sans_width(small, word);
    let room = (end - x).max(0.0);
    // a wildcard's "here: …" is what the card says here: it may take more of the head than a kind's word
    let share = if card.not_running.is_some() { 0.7 } else if card.worded || word == "source unreachable" { 0.6 } else { 0.45 };
    let word_w = if word_w <= room * share { word_w } else { 0.0 };
    let name_room = (room - word_w - if word_w > 0.0 { pad } else { 0.0 }).max(0.0);
    d.sans(x, o.1 + (head - font * 1.25) * 0.5, font, &sans_fit(d, &n.title, font, name_room), t.color.text);
    if word_w > 0.0 {
        d.sans(end - word_w, o.1 + (head - small * 1.25) * 0.5, small, word, t.color.muted);
    }
    (fold, editor, more)
}

/// A card's footer toggles ports that have no cable.
pub fn hidden_ports(d: &mut DrawList, t: &Tokens, body: Rect, zoom: f32, count: usize, open: bool, cursor: (f32, f32)) -> Rect {
    let h = t.size.rem(1.45) * zoom;
    let pad = t.size.pad * zoom;
    let font = t.size.small * zoom;
    let label = format!("{}{count}", if open { "−" } else { "+" });
    let w = d.sans_width(font, &label) + 2.0 * pad;
    let r = Rect { x: body.x + pad, y: body.y + body.h - h - pad * 0.5, w, h };
    let state = if r.has(cursor.0, cursor.1) { "hover" } else { "rest" };
    let ink = controls::tab_frame(d, t, r, h * 0.5, state);
    d.sans(r.x + pad, r.y + (h - font * 1.25) * 0.5, font, &label, ink);
    r
}

/// The editor's border-card copy, shared by the two widget hosts.
const INTERFACE_TITLES: [[&str; 2]; 2] = [["Interface · in", "Interface · out"], ["Interface · Eingang", "Interface · Ausgang"]];

pub fn border(d: &mut DrawList, t: &Tokens, border: &crate::view::Border, cam: &Cam, german: bool) -> Vec<(Rect, crate::Hit)> {
    use crate::weave::StubTarget;
    use protocol::spore_network::Direction;
    let r = cam.rect(border.rect);
    let z = cam.view.zoom;
    let pad = t.size.pad * z;
    let font = t.size.font * z;
    let small = t.size.small * z;
    let is_inlet = border.side == Direction::In;
    let radius = t.size.radius * z;
    let head = border.head_height * z;
    d.round_rect(r.x, r.y, r.w, r.h, radius, t.color.control);
    d.outline(r.x, r.y, r.w, r.h, (radius, t.size.edge), t.color.line);
    d.sans(r.x + pad, r.y + (head - font * 1.25) * 0.5, font, INTERFACE_TITLES[usize::from(german)][usize::from(!is_inlet)], t.color.text);
    let mut hits = Vec::with_capacity(border.rows.len());
    for (i, row) in border.rows.iter().enumerate() {
        let h = border.row_height * z;
        let row_rect = Rect { y: r.y + head + i as f32 * h, h, ..r };
        let ink = t.color.signals.of(row.signal);
        d.rect(row_rect.x, row_rect.y, row_rect.w, t.size.edge, t.color.line);
        d.sans(r.x + pad, row_rect.y + h * 0.12, font, &sans_fit(d, &row.label, font, r.w - 2.0 * pad), t.color.text);
        let sub_y = row_rect.y + h * 0.55;
        if row.local.is_none() {
            controls::status_chip(d, t, Rect { x: r.x + pad, y: sub_y, w: r.w - 2.0 * pad, h: h * 0.42 }, z,
                if german { "Anschluss fehlt" } else { "Missing local port" }, true);
        } else { match &row.target {
            StubTarget::Address { address: Some(address), name, far } => {
                let name = name.as_deref().unwrap_or(address);
                d.sans(r.x + pad, sub_y, small, &sans_fit(d, name, small, r.w - 2.0 * pad), t.color.muted);
                if *far {
                    controls::dashed(d, row_rect, 4.0 * z, t.size.edge, t.color.muted);
                }
            }
            StubTarget::Audio(Some(bus)) => {
                let suffix = if german { "Kan." } else { "ch" };
                let label = match bus.channels {
                    None => if german { "Kanalzahl offen" } else { "Channel count unresolved" }.into(),
                    Some(channels) if bus.label.is_empty() => format!("{channels} {suffix}"),
                    Some(channels) => {
                        let direction = if row.side == Side::In { "↓" } else { "↑" };
                        format!("{direction} {} · {channels} {suffix}", bus.label)
                    }
                };
                let meter = r.w * 0.15;
                d.sans(r.x + pad, sub_y, small, &sans_fit(d, &label, small, r.w - 3.0 * pad - meter), t.color.muted);
                d.round_rect(r.x + r.w - pad - meter, sub_y + small * 0.4, meter, small * 0.22, small * 0.11, faded(ink, 0.25));
            }
            _ => {}
        }
        }
        let pin = cam.s(crate::view::border_pin(border, i));
        d.pin(pin, font * 0.32, (row.signal.shape(), (1.0, 0.0)), ink, t.color.surface);
        hits.push((row_rect, crate::Hit::Stub(row.stub)));
    }
    hits
}

/// A condition's expression as a field on its card (#1199): the text in mono, the caret where it is typed, the field
/// outlined in the error colour while the expression is wrong. A text wider than the field ends in an ellipsis, or while
/// it is typed shows the part that holds the caret.
pub fn expression(d: &mut DrawList, t: &Tokens, rect: Rect, z: f32, text: &str, caret: Option<usize>, wrong: bool) {
    let (small, pad) = (t.size.small * z, t.size.pad * z);
    let field = Rect { y: rect.y + rect.h * 0.1, h: rect.h * 0.8, ..rect };
    d.round_rect(field.x, field.y, field.w, field.h, t.size.radius * z, t.color.control);
    controls::field_frame(d, t, field, if wrong { "error" } else if caret.is_some() { "on" } else { "rest" });
    if z < 0.45 {
        return;
    }
    let advance = d.advance(small).max(1.0);
    let room = ((field.w - 2.0 * pad) / advance).floor().max(1.0) as usize;
    let chars: Vec<char> = text.chars().collect();
    let at = caret.map(|byte| text.get(..byte.min(text.len())).map_or(chars.len(), |before| before.chars().count()));
    let start = match at {
        Some(at) if chars.len() >= room => (at + 1).saturating_sub(room),
        _ => 0,
    };
    let shown: String = if chars.len() <= room || caret.is_some() {
        chars.iter().skip(start).take(room).collect()
    } else {
        controls::fit(text, room)
    };
    let (x, y) = (field.x + pad, field.y + (field.h - small * 1.25) * 0.5);
    d.text(x, y, small, &shown, t.color.text);
    if wrong {
        // the part of the text the engine cannot read is underlined: the first problem's place
        if let Some(bad) = crate::builtin::condition_wrong_span(text) {
            let (from, to) = (bad.0.saturating_sub(start), bad.1.saturating_sub(start).min(room));
            if to > from && from < room {
                d.rect(x + from as f32 * advance, y + small * 1.2, (to - from) as f32 * advance, (1.0 * z).max(1.0), t.color.stop);
            }
        }
    }
    if let Some(at) = at {
        d.rect(x + at.saturating_sub(start) as f32 * advance, y, (1.0 * z).max(1.0), small * 1.25, t.color.text);
    }
}

/// the picture of what it plays, under its pins
fn preview(d: &mut DrawList, t: &Tokens, n: &Node, (o, w, h): ((f32, f32), f32, f32), z: f32, v: &dyn Seen) {
    let (true, false, Some(key)) = (v.previews(), n.collapsed, n.picture.as_deref()) else { return };
    let (small, pad) = (t.size.small * z, t.size.pad * z);
    let ph = (5.0 * t.size.rem(1.0) - t.size.pad) * z;
    let pw = (ph * 264.0 / 168.0).min(w - 2.0 * pad);
    let (px, py) = (o.0 + (w - pw) * 0.5, o.1 + h - ph - pad * 0.5);
    match v.picture(key) {
        Some(id) => d.picture(px, py, pw, ph, id),
        None => {
            d.round_rect(px, py, pw, ph, t.size.radius * z, t.color.within);
            if z >= 0.55 {
                d.text(px + pad * 0.6, py + pad * 0.4, small, &controls::fit(key, (pw / d.advance(small)) as usize), t.color.muted);
            }
        }
    }
}

fn face_rows(d: &mut DrawList, t: &Tokens, node: &Node, body: Rect, cam: &Cam, rows: &[FaceRow<'_>], shown: &dyn Seen) -> Vec<(Rect, FaceHit)> {
    let mut hits = Vec::new();
    let rem = cam.unit * cam.view.zoom;
    let font = t.size.small * cam.view.zoom;
    let pad = t.size.pad * cam.view.zoom;
    let h = 1.5 * rem;
    for (i, row) in rows.iter().enumerate() {
        let pin = row.pin.and_then(|(side, i)| match side {
            Side::In => node.ins.get(i),
            Side::Out => node.outs.get(i),
        });
        let value = shown.control_value(&node.id, &row.item.id).or_else(|| pin.and_then(|p| p.value.as_deref()?.parse::<f64>().ok()))
            .or(row.item.value).or(row.item.default).unwrap_or(0.0);
        let (min, max) = (row.item.min.unwrap_or(0.0), row.item.max.unwrap_or(1.0));
        let fraction = if max > min { ((value - min) / (max - min)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let y = body.y + 2.0 * rem + (i as f32 + 0.2) * h;
        let control = Rect { x: body.x + body.w - 3.0 * rem, y, w: 2.0 * rem, h };
        let hide_label = matches!(row.control, Some(Control::Button));
        if !hide_label {
            let cap = if row.control.is_some() { body.w - 4.0 * rem } else { body.w - 2.0 * pad };
            let label = sans_fit(d, &row.item.label, font, cap);
            let x = if row.item.dir == Side::Out && row.control.is_none() { body.x + body.w - pad - d.sans_width(font, &label) } else { body.x + pad };
            d.sans(x, y + (h - font * 1.25) * 0.5, font, &label, t.color.text);
        }
        let meter = Rect { y: y + h * 0.42, h: h * 0.16, ..control };
        let mut hit = control;
        match row.control {
            Some(Control::Knob) => controls::inline_knob(d, t, control, fraction, false),
            Some(Control::Toggle) => { controls::switch(d, t, Rect { y: y + h * 0.2, h: h * 0.6, ..control }, value >= 0.5); }
            Some(Control::Button) => {
                // a button that holds a value is one of a choice: the chosen one is on
                let state = if row.item.value.is_some_and(|v| v >= 0.5) { "on" } else { "rest" };
                let label = sans_fit(d, &row.item.label, font, body.w - 4.0 * pad);
                hit = Rect { x: body.x + pad, y: y + h * 0.06, w: d.sans_width(font, &label) + 2.0 * pad, h: h * 0.88 };
                let ink = controls::tab_frame(d, t, hit, hit.h * 0.5, state);
                d.sans(hit.x + pad, y + (h - font * 1.25) * 0.5, font, &label, ink);
            }
            Some(Control::Scrub | Control::Pills) => {
                controls::level_bar(d, t, meter, fraction, t.color.muted);
                d.text(control.x, y, font, &format!("{value:.2}"), t.color.text);
            }
            Some(Control::Level | Control::Wave | Control::Scope | Control::Steps) => {
                controls::level_bar(d, t, meter, fraction, t.color.signals.of(row.item.signal));
            }
            None => {}
        }
        if row.text_edit {
            let text = row.item.text.as_deref().unwrap_or("");
            let shown = deck_space::story::Look::parse(text).map_or_else(|| text.to_string(), |look| look.name().to_string());
            let shown = sans_fit(d, &shown, font, 2.6 * rem);
            let w = d.sans_width(font, &shown);
            d.sans(control.x + control.w - w, y + (h - font * 1.25) * 0.5, font, &shown, t.color.muted);
            hits.push((control, FaceHit::Text(row.item_index)));
        } else if row.item.signal != protocol::spore_network::Signal::Audio {
            if let Some(action @ (Control::Knob | Control::Scrub | Control::Toggle | Control::Button)) = row.control {
                hits.push((hit, FaceHit::Control(row.item_index, action)));
            }
        }
    }
    hits
}

/// the pins on the card's edge in their signal's colour; open and near enough, each its label and its value in mono
fn pins(d: &mut DrawList, t: &Tokens, n: &Node, p: &Placed, cam: &Cam, w: f32, face: &[FaceRow<'_>]) {
    let z = cam.view.zoom;
    let (small, pad) = (t.size.small * z, t.size.pad * z);
    let r = t.size.rem(0.32) * z;
    let flow = cam.dir.flow();
    let labels = z >= 0.55 && !n.collapsed;
    let ink = faded(t.color.text, 0.8);
    for (pins, at, inlet) in [(&n.ins, &p.ins, true), (&n.outs, &p.outs, false)] {
        let mut drawn: Vec<(f32, f32)> = Vec::new();
        for (index, (pin, q)) in pins.iter().zip(at).enumerate() {
            let q = cam.s(*q);
            if !drawn.contains(&q) {
                d.pin(q, r, (pin.signal.shape(), flow), t.color.signals.of(pin.signal), t.color.control);
                if pin.optional {
                    // an optional inlet is drawn open: its pin hollow, the card's ground in its middle (#1178)
                    d.disc(q.0, q.1, r * 0.45, t.color.control);
                }
                drawn.push(q);
            }
            let side = if inlet { Side::In } else { Side::Out };
            if !labels || face.iter().any(|row| row.pin == Some((side, index))) {
                continue;
            }
            if cam.dir == Direction::Tb {
                // a label keeps to its pin's share of the edge
                let max = w / pins.len() as f32 * 0.95;
                let label = sans_fit(d, &pin.label, small, max);
                let lw = d.sans_width(small, &label);
                let ly = if inlet { q.1 - r - small * 1.4 } else { q.1 + r + small * 0.2 };
                d.sans(q.0 - lw * 0.5, ly, small, &label, ink);
                continue;
            }
            let ly = q.1 - small * 0.65;
            let value = pin.value.as_deref().map(|x| controls::fit(x, ((w * 0.3) / d.advance(small)) as usize)).unwrap_or_default();
            let vw = if value.is_empty() { 0.0 } else { d.advance(small) * value.chars().count() as f32 + pad * 0.6 };
            let label = sans_fit(d, &pin.label, small, (w * 0.5 - vw).max(0.0));
            let lw = d.sans_width(small, &label);
            if inlet {
                let lx = q.0 + r + pad * 0.6;
                d.sans(lx, ly, small, &label, ink);
                if !value.is_empty() {
                    d.text(lx + lw + pad * 0.6, ly, small, &value, t.color.muted);
                }
            } else {
                let lx = q.0 - r - pad * 0.6 - lw;
                d.sans(lx, ly, small, &label, ink);
                if !value.is_empty() {
                    d.text(lx - vw, ly, small, &value, t.color.muted);
                }
            }
        }
    }
}

/// the focus flash: a ring that closes in, and the skeleton shimmer, a light band sweeping across once
fn flash(d: &mut DrawList, t: &Tokens, (o, w, h): ((f32, f32), f32, f32), radius: f32, kind: [f32; 4], a: f32) {
    let k = 1.0 - a;
    d.outline(o.0 - 3.0 * k, o.1 - 3.0 * k, w + 6.0 * k, h + 6.0 * k, (radius + 3.0 * k, 1.0 + 2.5 * k), faded(kind, k));
    let band = w * 0.35;
    let x = o.0 - band + (w + band) * a;
    let light = faded(t.color.text, 0.12 * k);
    let clear = faded(t.color.text, 0.0);
    let (l0, l1) = (x.max(o.0), (x + band * 0.5).min(o.0 + w));
    if l1 > l0 {
        d.gradient(l0, o.1, l1 - l0, h, [clear, light, light, clear]);
    }
    let (r0, r1) = ((x + band * 0.5).max(o.0), (x + band).min(o.0 + w));
    if r1 > r0 {
        d.gradient(r0, o.1, r1 - r0, h, [light, clear, clear, light]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_kit::base::canvas::View;
    use deck_kit::base::graph::Pin;
    use deck_kit::base::signal::Signal;
    use deck_kit::base::tokens::Theme;

    /// a widget's state with nothing on but the selection
    #[derive(Default)]
    struct Still {
        selected: Vec<String>,
    }

    impl Seen for Still {
        fn selected(&self, id: &str) -> bool {
            self.selected.iter().any(|s| s == id)
        }
        fn flashing(&self, _: &str) -> Option<f32> {
            None
        }
        fn previews(&self) -> bool {
            false
        }
        fn picture(&self, _: &str) -> Option<u64> {
            None
        }
        fn secs(&self) -> f32 {
            0.0
        }
        fn blob(&self) -> Option<(f32, f32)> {
            None
        }
    }

    fn paint_noted(n: &Node, selected: bool, not_running: Option<&'static str>) -> DrawList {
        let t = Tokens::new(Theme::Night, 16.0);
        let mut d = DrawList::new(0.6);
        let cam = Cam { at: (0.0, 0.0), view: View::default(), unit: 16.0, dir: Direction::Lr };
        let p = Placed { rect: Rect { x: 0.0, y: 0.0, w: 320.0, h: 96.0 }, ins: vec![(0.0, 48.0); n.ins.len()], outs: vec![(320.0, 48.0); n.outs.len()] };
        let mut v = Still::default();
        if selected {
            v.selected.push(n.id.clone());
        }
        card(&mut d, &t, Card { node: n, placed: &p, tint: None, playable: false, enterable: false, openable: false, worded: false, not_running, problem_rows: 0, has_footer: false, face: &[] }, &cam, &v);
        d
    }

    fn paint(n: &Node, selected: bool) -> DrawList {
        paint_noted(n, selected, None)
    }

    #[test]
    fn the_head_says_the_name_and_the_kind_and_a_pin_its_value() {
        let n = Node { id: "left".into(), title: "left".into(), kind: "character", ins: vec![Pin::new("mood", Signal::Control).valued("shy")], ..Node::default() };
        let d = paint(&n, false);
        assert_eq!(d.texts(), ["left", "character", "mood", "shy"]);
    }

    #[test]
    fn a_spore_whose_driver_is_not_here_says_so_in_its_head() {
        let n = Node { id: "mixer".into(), title: "mixer".into(), kind: "sound", detail: "mixes sound".into(), ..Node::default() };
        let d = paint_noted(&n, false, Some("not running here"));
        assert_eq!(d.texts(), ["mixer", "not running here"]);
    }

    #[test]
    fn a_far_card_is_dashed_and_says_when_its_source_cannot_be_reached() {
        let near = Node { id: "e".into(), title: "back".into(), kind: "event", ..Node::default() };
        let far = Node { far: true, detail: format!("Listener on — {}", crate::menu::UNREACHABLE), ..near.clone() };
        let (a, b) = (paint(&near, false), paint(&far, false));
        assert!(b.prims().len() > a.prims().len(), "dashes are many segments where a solid outline is one shape");
        assert_eq!(b.texts(), ["back", "source unreachable"]);
        assert_eq!(a.texts(), ["back", "event"]);
    }

    #[test]
    fn an_optional_inlet_is_drawn_open_apart_from_a_required_one() {
        let node = |optional| Node { id: "draw".into(), title: "draw".into(), kind: "action",
            ins: vec![Pin::new("sketch", Signal::Picture).optional(optional)], ..Node::default() };
        let (required, optional) = (paint(&node(false), false), paint(&node(true), false));
        assert_eq!(optional.prims().len(), required.prims().len() + 1, "the open pin's hollow is one more shape");
        assert_eq!(optional.texts(), required.texts(), "the label stays the same");
    }

    #[test]
    fn a_long_name_ends_in_an_ellipsis_and_the_kind_stays() {
        let n = Node { id: "row".into(), title: "ch3.yellowmouse-enters-the-stage-from-far-away".into(), kind: "event", ..Node::default() };
        let d = paint(&n, false);
        let texts = d.texts();
        assert!(texts[0].ends_with('…') && texts[0].starts_with("ch3."), "{texts:?}");
        assert_eq!(texts[1], "event");
    }

    #[test]
    fn a_condition_expression_is_a_field_with_its_caret_and_the_wrong_part_underlined() {
        let t = Tokens::new(Theme::Night, 16.0);
        let rect = Rect { x: 0.0, y: 0.0, w: 320.0, h: 32.0 };
        let paint = |text: &str, caret: Option<usize>, wrong: bool| {
            let mut d = DrawList::new(0.6);
            expression(&mut d, &t, rect, 1.0, text, caret, wrong);
            d
        };
        let text = "view = \"wide\"";
        let (rest, typing, wrong) = (paint(text, None, false), paint(text, Some(text.len()), false), paint(text, None, true));
        assert_eq!(rest.texts(), [text]);
        assert_eq!(typing.prims().len(), rest.prims().len() + 1, "the caret is one shape");
        assert_eq!(wrong.prims().len(), rest.prims().len() + 1, "the underline is one shape");
        let long = "view == \"wide\" && mood != \"calm\" && extra != \"\" && night == \"yes\"";
        assert!(paint(long, None, false).texts()[0].ends_with('…'));
        assert!(!paint(long, Some(long.len()), false).texts()[0].ends_with('…'), "typed, the part with the caret shows");
    }
}
