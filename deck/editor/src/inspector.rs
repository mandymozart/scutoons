//! The inspector (#456; owner 2026-11-09: "the right side is the inspector ... it should show what can be set on the current
//! node"): what the selection is and what can be set on it – the rig, a track or a node. It draws and says where its fields
//! landed; the values and their ranges are the core's.
use crate::stage::{Param, Stage};
use crate::wires::Port;
use deck_space::modreg::PageSpec;
use deck_kit::editor::colour;
use deck_kit::editor::controls::{self, Rect};
use deck_kit::base::draw::DrawList;
use deck_kit::base::tokens::Tokens;

/// what is selected
#[derive(Debug, Clone, PartialEq)]
pub enum Sel {
    Rig,
    Track(String),
    /// a node of the graph, by index
    Node(usize),
    /// a rig the open rig carries, at the spot of its body it hangs at (body.rs `Attached`, #1226 U8)
    Part(String),
}

/// a character field a click types into (#1146): the persona the rig subject names
/// (`character.<id>[.<persona>]`, the base `regular` without one) and its looks
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CharField {
    /// the persona's 3D model: a `.glb`'s CDN path; empty takes it off
    Model,
    /// its body preset for the mannequin fallback: `two-legs` | `more-legs` | `wings`; empty or `two-legs` clears it
    Body,
    /// its idle (#817): `clip:<name>` or `animation:<path>`; empty = the model's own first clip
    Idle,
    /// this look's own model (its index in the persona's looks); empty = the persona's is used
    LookModel(usize),
    /// this look's A-pose image (its index); empty takes it off
    Apose(usize),
}

/// a field you can drag
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Field {
    /// one of the rig's knobs
    Knob(usize),
    /// an input of a node
    Param(usize, usize),
    /// an area tab of a node's sections (node, area): its first page, pressed again its next page
    Area(usize, usize),
    /// a far world node's address (by its graph node): a click opens the address book
    Address(usize),
    /// takes the selected track or node away
    Remove,
    /// the selected track armed or disarmed (it takes the hand, its monitoring on)
    Arm,
    /// the rig's stage background: a click on its value types it, on its swatch opens the colour picker
    Background,
    BackgroundColour,
    /// the rig's body model: a click types the `.glb`'s CDN path, empty takes the body off (#1146)
    Body,
    /// the rig's policy: a click types the `module:<id>` that drives it – a new id writes the policy's first files and
    /// attaches them, empty takes the policy off (#1146)
    Policy,
    /// a field of the open `character:<id>` document: a persona's or look's model, body, idle or A-pose (#1146)
    Character(CharField),
    /// the preset select: opens the whole list (every preset, none first where the line has it)
    PresetMenu,
    /// the working state saved as a new preset (a name is typed)
    PresetSaveAs,
    /// the loaded preset saved: your own overwritten, a factory one derived
    PresetSave,
}

#[derive(Debug, Default)]
pub struct ApplyView {
    replay: Vec<deck_space::rig::ApplyEntry>,
    missing: Vec<deck_space::rig::ApplyEntry>,
    missing_of: Option<(String, String)>,
}

impl ApplyView {
    pub fn replace_replay(&mut self, replay: Vec<deck_space::rig::ApplyEntry>) {
        self.replay = replay;
    }

    pub fn carry_missing(&mut self, previous: &mut Self) {
        self.missing = std::mem::take(&mut previous.missing);
        self.missing_of = previous.missing_of.take();
    }

    pub fn load_missing(&mut self, rig: &str, preset: &str, missing: Vec<deck_space::rig::ApplyEntry>) {
        self.missing = missing;
        self.missing_of = Some((rig.into(), preset.into()));
    }

    pub fn clear_missing(&mut self) {
        self.missing.clear();
        self.missing_of = None;
    }

    pub fn rows(&self, sel: &Sel, rig: &str, loaded_id: Option<&str>) -> Vec<deck_space::rig::ApplyEntry> {
        let scope = self.missing_of.as_ref().is_some_and(|(r, p)| r == rig && Some(p.as_str()) == loaded_id);
        self.replay.iter().chain(self.missing.iter().filter(|_| scope)).filter(|e| match sel {
            Sel::Rig => true,
            Sel::Track(id) => e.track.as_ref() == Some(id),
            _ => false,
        }).cloned().collect()
    }
}

/// The one preset line (#1144): a rig's, a track's instrument's or a scene member's presets – the names, the one loaded,
/// whether the knobs left it, whether it is the platform's or pinned to an old version.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetLine {
    /// the selection may play on a preset (a rig on its own, a track, a scene member)
    pub shown: bool,
    pub names: Vec<String>,
    pub loaded: Option<usize>,
    /// the working state left the loaded preset as the server has it
    pub dirty: bool,
    /// the loaded one is a factory preset: Save derives
    pub factory: bool,
    /// the loaded one is pinned to an older version (a placement holds it back)
    pub pinned: bool,
    /// a held preset that is not in `names` (a pin on a version the listing dropped, or the listing lost it): its
    /// label shows as the value instead of "none" – a track's pin keeps its exact identity (#1144)
    pub held: Option<String>,
    /// a "none" choice first (the instrument's or the rig's own values); else none is the working state
    pub none: bool,
    /// the working state may be saved (the rig's own line; a member's or a track's picks only)
    pub saving: bool,
    /// Save writes over the loaded one (on the rig's line a factory one derives)
    pub over: bool,
    /// the working state may be saved as a new one
    pub as_new: bool,
    /// what the "none" of `none` stands for in the value row
    pub none_text: &'static str,
    pub rows: Vec<deck_space::rig::ApplyEntry>,
}

impl Default for PresetLine {
    fn default() -> PresetLine {
        PresetLine { shown: false, names: Vec::new(), loaded: None, dirty: false, factory: false, pinned: false, held: None, none: false, saving: true, over: true, as_new: true, none_text: "the working state", rows: Vec::new() }
    }
}

impl PresetLine {
    /// the row's value: the loaded preset with a star once a knob moved, marked factory or pinned; a held identity
    /// (`id@version` for a pin, a kept or member's own label) wins over the listed name – "not listed" added only
    /// when it is absent from the list –, never "none" while a preset still plays; else what "none" is
    pub fn value(&self) -> String {
        let marks = format!("{}{}{}", if self.dirty { " *" } else { "" }, if self.factory { " · factory" } else { "" }, if self.pinned { " · pinned" } else { "" });
        if let Some(h) = &self.held {
            return format!("{h}{marks}{}", if self.loaded.is_none() { " · not listed" } else { "" });
        }
        match self.loaded.and_then(|i| self.names.get(i)) {
            Some(n) => format!("{n}{marks}"),
            None => format!("none · {}{}", self.none_text, if self.dirty { " *" } else { "" }),
        }
    }

    /// the list row that is on: the loaded one; "none" only while no preset is held at all (#1144)
    pub fn on(&self, i: usize) -> bool {
        self.loaded == Some(i) || (self.none && i == usize::MAX && self.loaded.is_none() && self.held.is_none())
    }

    /// the select's list: "none · …" first where `none` (`usize::MAX`), then every preset in its order – the whole
    /// list, however narrow the panel
    pub fn choices(&self) -> Vec<(usize, String)> {
        let none = self.none.then(|| (usize::MAX, format!("none · {}", self.none_text)));
        none.into_iter().chain(self.names.iter().enumerate().map(|(i, n)| (i, n.clone()))).collect()
    }

    /// the buttons: Save as preset where a new one may be made, Save once a loaded one is dirty; none where a choice is only picked
    pub fn buttons(&self) -> Vec<(&'static str, Field)> {
        if !self.saving {
            return Vec::new();
        }
        let mut out = Vec::new();
        if self.as_new {
            out.push(("Save as preset", Field::PresetSaveAs));
        }
        if self.loaded.is_some() && self.dirty && self.over {
            out.push((if self.factory { "Save (derives)" } else { "Save" }, Field::PresetSave));
        }
        out
    }
}

/// the PRESET section: the loaded one on a select field (its press opens the whole list as `PresetMenu`, the menu's
/// rows are `line.choices()`), the buttons after.
pub fn presets(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, line: &PresetLine) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    *y += controls::section(d, t, area.x, *y, area.w, "PRESET", false);
    let font = t.size.font;
    d.sans(area.x, *y + (t.size.tree_row - font * 1.25) * 0.5, font, "preset", t.color.muted);
    let x = area.x + (area.w * 0.42).min(96.0);
    let r = Rect { x, y: *y, w: area.x + area.w - x, h: t.size.row };
    controls::field(d, t, r, &line.value(), ("field", "rest"), true);
    if !line.choices().is_empty() {
        out.push((r, Field::PresetMenu));
    }
    *y += t.size.row;
    let buttons = line.buttons();
    if !buttons.is_empty() {
        let names: Vec<&str> = buttons.iter().map(|b| b.0).collect();
        for (r, (_, f)) in controls::pills(d, t, area.x, *y + 2.0, t.size.row - 4.0, &names, usize::MAX).into_iter().zip(buttons) {
            out.push((r, f));
        }
        *y += t.size.row;
    }
    for entry in &line.rows {
        use deck_space::rig::{AppliedValue, ApplyReason};
        let path = entry.knob_path().unwrap_or_else(|| entry.path.clone());
        let reason = match entry.reason {
            ApplyReason::PolicyOwned => "policy owned",
            ApplyReason::OutOfRange => "out of range",
            ApplyReason::Missing => "missing",
        };
        let used = match &entry.used {
            Some(AppliedValue::Scalar { value }) => format!(" — used {}", crate::number(*value)),
            Some(AppliedValue::PolicyOutput { path }) => format!(" — used {path}"),
            None => String::new(),
        };
        let bounds = entry.bounds.map(|[min, max]| format!(" — bounds {} to {}", crate::number(min), crate::number(max))).unwrap_or_default();
        let text = format!("{path}: {reason} — requested {}{used}{bounds}", crate::number(entry.requested));
        for text in deck_kit::editor::info::wrap(&text, (area.w / d.advance(t.size.small)).max(8.0) as usize) {
            d.text(area.x, *y, t.size.small, &text, t.color.warn);
            *y += t.size.small * 1.5;
        }
    }
    out
}

/// Which page of a node's sections the inspector shows: an area (its tab) and a page of it. One button per area, the
/// Analog Four's way: a press on another area opens its first page, a press on the open one its next page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Paging {
    pub node: usize,
    pub area: usize,
    pub page: usize,
}

/// the areas of `pages` in their order, each with the indices of its pages
pub fn areas(pages: &[PageSpec]) -> Vec<(&'static str, Vec<usize>)> {
    let mut out: Vec<(&'static str, Vec<usize>)> = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        match out.iter_mut().find(|(a, _)| *a == p.area) {
            Some((_, list)) => list.push(i),
            None => out.push((p.area, vec![i])),
        }
    }
    out
}

impl Paging {
    /// where `node` stands: this paging if it is that node's, else its first page
    pub fn of(self, node: usize) -> Paging {
        if self.node == node {
            self
        } else {
            Paging { node, area: 0, page: 0 }
        }
    }

    /// a press on area tab `area` of `node`, which has `count` pages
    pub fn press(self, node: usize, area: usize, count: usize) -> Paging {
        let now = self.of(node);
        let page = if now.area == area { (now.page + 1) % count.max(1) } else { 0 };
        Paging { node, area, page }
    }

    /// page `area/page` of `pages` opened on `node`
    pub fn at(node: usize, pages: &[PageSpec], key: &str) -> Option<Paging> {
        areas(pages).iter().enumerate().find_map(|(a, (_, list))| list.iter().position(|&i| pages[i].key == key).map(|page| Paging { node, area: a, page }))
    }
}

/// the knobs' grid: two rows of four
const COLUMNS: usize = 4;

/// A node's sections: the area tabs, the open area's page names (the shown one bright) and its page as two rows of four
/// knobs; a knob place without a parameter stays, so twin pages line up. The parameters it placed.
#[allow(clippy::too_many_arguments)]
fn sections(d: &mut DrawList, t: &Tokens, (area, y): (Rect, &mut f32), node: usize, pages: &[PageSpec], params: &[Param], paging: Paging, hot: Option<Field>, out: &mut Vec<(Rect, Field)>) {
    let list = areas(pages);
    let now = paging.of(node);
    let a = now.area.min(list.len().saturating_sub(1));
    let names: Vec<&str> = list.iter().map(|(n, _)| *n).collect();
    let h = t.size.row - 4.0;
    for (i, r) in controls::pills(d, t, area.x, *y, h, &names, a).into_iter().enumerate() {
        out.push((r, Field::Area(node, i)));
    }
    *y += t.size.row;
    let Some((_, in_area)) = list.get(a) else { return };
    let shown = in_area[now.page.min(in_area.len() - 1)];
    let small = t.size.small;
    let mut x = area.x;
    for &i in in_area {
        let name = pages[i].page;
        d.sans(x, *y, small, name, if i == shown { t.color.text } else { t.color.muted });
        x += d.sans_width(small, name) + t.size.pad;
    }
    *y += small * 1.8;
    let labels = knob_labels(&pages[shown].slots);
    let cell = area.w / COLUMNS as f32;
    let tall = (cell * 1.05).min(t.size.row * 3.2);
    for (k, slot) in pages[shown].slots.iter().enumerate() {
        let r = Rect { x: area.x + (k % COLUMNS) as f32 * cell, y: *y + (k / COLUMNS) as f32 * tall, w: cell, h: tall - t.size.pad * 0.5 };
        let Some(p) = slot.and_then(|name| params.iter().find(|p| p.name == name)) else {
            controls::knob(d, t, r, "", None, false);
            continue;
        };
        let field = Field::Param(node, p.port);
        let value = match &p.linked {
            Some(from) => format!("< {from}"),
            None => crate::number(p.value),
        };
        let f = if p.linked.is_some() { 0.0 } else { p.spec.norm(p.value) };
        controls::knob(d, t, r, labels[k], Some((&value, f)), hot == Some(field));
        if p.linked.is_none() {
            out.push((r, field));
        }
    }
    *y += tall * 2.0;
}

/// What a page's knobs say: their names without the prefix the page already names (`o1_wave` on OSC 1 is `wave`), the
/// whole names where that would leave two the same.
fn knob_labels(slots: &[Option<&'static str>]) -> Vec<&'static str> {
    let short: Vec<&'static str> = slots.iter().map(|s| s.map_or("", |n| n.split_once('_').map_or(n, |(_, rest)| rest))).collect();
    let unique = short.iter().enumerate().all(|(i, a)| a.is_empty() || !short[..i].contains(a));
    if unique {
        short
    } else {
        slots.iter().map(|s| s.unwrap_or("")).collect()
    }
}

/// The stage background's row as a rig, a scene, a show or a module shows it: its own, else what it falls back to.
#[derive(Debug, Clone, PartialEq)]
pub struct BackgroundRow {
    pub value: String,
    pub swatch: Option<[f32; 3]>,
    /// said under the row: a video that does not play yet, how a module sets it
    pub note: Option<String>,
}

// TODO(#326): a video background plays once the deck decodes video
pub const VIDEO_NOTE: &str = "a video does not play on the stage yet: black";

pub fn background_row(own: Option<&deck_space::Background>, unset: &str) -> BackgroundRow {
    let Some(b) = own else { return BackgroundRow { value: format!("none · {unset}"), swatch: None, note: None } };
    let note = b.video.is_some().then(|| VIDEO_NOTE.to_string());
    BackgroundRow { value: b.text().to_string(), swatch: b.rgb(), note }
}

/// The row drawn, its note under it; the swatch's place (the colour picker) and the value's (a click types it).
pub fn background(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, row: &BackgroundRow) -> (Rect, Rect) {
    let top = *y;
    let (swatch, _) = colour::swatch_field(d, t, area, y, "background", &row.value, row.swatch.map(colour::bytes));
    let at = Rect { x: area.x, y: top, w: area.w, h: *y - top };
    if let Some(note) = &row.note {
        let small = t.size.small;
        for line in deck_kit::editor::info::wrap(note, (area.w / d.advance(small)).max(8.0) as usize).into_iter().take(3) {
            d.text(area.x, *y, small, &line, t.color.muted);
            *y += small * 1.5;
        }
        *y += t.size.pad * 0.5;
    }
    (swatch, at)
}

/// The rig's body row: its model's `.glb` path or "none · its being"; the row's place (a click types it) back.
fn body(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, model: Option<&str>) -> Rect {
    let top = *y;
    let font = t.size.font;
    d.sans(area.x, *y + (t.size.tree_row - font * 1.25) * 0.5, font, "body", t.color.muted);
    let x = area.x + (area.w * 0.42).min(96.0);
    let r = Rect { x, y: *y, w: area.x + area.w - x, h: t.size.row };
    controls::field(d, t, r, model.unwrap_or("none · its being"), ("field", "rest"), true);
    *y += t.size.row;
    Rect { x: area.x, y: top, w: area.w, h: *y - top }
}

/// A character field's row: its label left, its value or `empty` in a field a click types into; the row's place back.
fn char_row(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, label: &str, value: Option<&str>) -> Rect {
    let top = *y;
    let font = t.size.font;
    d.sans(area.x, *y + (t.size.tree_row - font * 1.25) * 0.5, font, label, t.color.muted);
    let x = area.x + (area.w * 0.42).min(96.0);
    let r = Rect { x, y: *y, w: area.x + area.w - x, h: t.size.row };
    controls::field(d, t, r, value.filter(|v| !v.is_empty()).unwrap_or("none"), ("field", "rest"), true);
    *y += t.size.row;
    Rect { x: area.x, y: top, w: area.w, h: *y - top }
}

/// The persona's authored 3D side on its `character:<id>` document (the Creator's character Rig tab,
/// character-rig-panel.svelte): its model, body preset and idle, then each look's own model and A-pose.
fn character(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, art: &deck_space::character_art::PersonaArt, out: &mut Vec<(Rect, Field)>) {
    *y += controls::section(d, t, area.x, *y, area.w, "CHARACTER", true);
    controls::row(d, t, area, y, "persona", &art.id);
    for (label, value, field) in [
        ("model", art.model.as_deref(), CharField::Model),
        ("body", (art.body != "two-legs").then_some(art.body.as_str()), CharField::Body),
        ("idle", (!art.idle.is_empty()).then_some(art.idle.as_str()), CharField::Idle),
    ] {
        out.push((char_row(d, t, area, y, label, value), Field::Character(field)));
    }
    for (i, l) in art.looks.iter().enumerate() {
        controls::row(d, t, area, y, "look", if l.default { format!("{} · default", l.id) } else { l.id.clone() }.as_str());
        out.push((char_row(d, t, area, y, "  model", l.model.as_deref()), Field::Character(CharField::LookModel(i))));
        out.push((char_row(d, t, area, y, "  a-pose", l.apose.as_deref()), Field::Character(CharField::Apose(i))));
    }
}

/// The rows a part's inspector shows (#1226 U8): the spot it hangs at, the rig it is, its body and height and its
/// instruments – from the rig the catalog gave for the subject, with the rig it extends already folded in (`stage::Stage::set_parts`).
fn part_facts<'a>(attach: Option<&'a deck_space::rig::body::Attached>, part: Option<&'a deck_space::rig::Bundle>) -> Vec<(&'static str, String)> {
    let body = part.and_then(|p| p.rig.body.as_ref());
    let mut instruments: Vec<&str> = Vec::new();
    if let Some(p) = part {
        for track in &p.rig.tracks {
            if !instruments.contains(&track.instrument.as_str()) {
                instruments.push(track.instrument.as_str());
            }
        }
    }
    let height = body.and_then(|b| b.height).map_or_else(|| "–".to_string(), |h| {
        let number = format!("{h:.2}");
        format!("{} m", number.trim_end_matches('0').trim_end_matches('.'))
    });
    vec![
        ("subject", attach.and_then(deck_space::rig::body::Attached::subject).unwrap_or("–").to_string()),
        ("body", body.map_or_else(|| "–".to_string(), |b| b.model.clone())),
        ("height", height),
        ("hangs at", attach.map_or_else(|| "–".to_string(), |a| a.spot.clone())),
        ("instrument", if instruments.is_empty() { "–".to_string() } else { instruments.join(" · ") }),
    ]
}

/// The rig's policy row: the `module:<id>` driving it or "none · the tables alone"; the row's place (a click types it)
/// back.
fn policy(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, module: Option<&str>) -> Rect {
    let top = *y;
    let font = t.size.font;
    d.sans(area.x, *y + (t.size.tree_row - font * 1.25) * 0.5, font, "policy", t.color.muted);
    let x = area.x + (area.w * 0.42).min(96.0);
    let r = Rect { x, y: *y, w: area.x + area.w - x, h: t.size.row };
    controls::field(d, t, r, module.unwrap_or("none · the tables alone"), ("field", "rest"), true);
    *y += t.size.row;
    Rect { x: area.x, y: top, w: area.w, h: *y - top }
}

fn remove(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, out: &mut Vec<(Rect, Field)>) {
    if let Some(r) = controls::pills(d, t, area.x, *y, t.size.row - 4.0, &["Remove"], usize::MAX).into_iter().next() {
        out.push((r, Field::Remove));
    }
    *y += t.size.row;
}

fn knobs(d: &mut DrawList, t: &Tokens, stage: &Stage, (area, y): (Rect, &mut f32), track: Option<&str>, hot: Option<Field>, out: &mut Vec<(Rect, Field)>) {
    let prefix = track.map(|t| format!("{t}_"));
    let shown: Vec<usize> = (0..stage.knobs.len()).filter(|&i| prefix.as_ref().is_none_or(|p| stage.knobs[i].path.starts_with(p.as_str()))).collect();
    if shown.is_empty() {
        return;
    }
    *y += controls::section(d, t, area.x, *y, area.w, "KNOBS", false);
    for i in shown {
        let k = &stage.knobs[i];
        let v = stage.value(k);
        let f = crate::fraction(v, k.min, k.max, k.log);
        let r = Rect { x: area.x, y: *y, w: area.w, h: t.size.row };
        // the live layer over it: the bar plays the live value, the mark and the first number are yours (what is saved)
        let (text, hand) = match stage.live(k) {
            Some(h) => (format!("{} · live {}", crate::number(h.hand), crate::number(h.live)), Some(crate::fraction(h.hand, k.min, k.max, k.log))),
            None => (crate::number(v), None),
        };
        let bar = controls::scrub(d, t, r, &k.label, &text, f, hot == Some(Field::Knob(i)));
        if let Some(h) = hand {
            d.rect(r.x + (r.w - 2.0) * h.clamp(0.0, 1.0), r.y + 2.0, 2.0, r.h - 4.0, t.color.text);
        }
        out.push((bar, Field::Knob(i)));
        *y += t.size.row;
    }
}

fn port_line(d: &mut DrawList, t: &Tokens, area: Rect, y: &mut f32, p: &Port) {
    let c = if p.input { t.color.text } else { t.color.muted };
    d.disc(area.x + 5.0, *y + t.size.tree_row * 0.5, 4.0, c);
    d.text(area.x + 16.0, *y + 5.0, t.size.font, &p.name, t.color.text);
    let other = p.cables.last().map_or(p.ty.to_string(), |c| format!("< {}", c.from));
    let w = d.advance(t.size.small) * other.chars().count() as f32;
    d.text(area.x + area.w - w, *y + 6.0, t.size.small, &other, t.color.muted);
    *y += t.size.tree_row;
}

/// draw it inside `area`; `edits` false (Play) leaves out the rows whose edits do not last: presets, Remove.
/// `character`: the persona the open rig's subject names on its `character:<id>` document (none for other subjects or
/// while it is asked) – its model, body, idle and its looks' model and A-pose are typed here (#1146).
pub fn draw(d: &mut DrawList, t: &Tokens, area: Rect, (stage, line): (&Stage, &PresetLine), sel: &Sel, (paging, edits): (Paging, bool), (hot, character): (Option<Field>, Option<&deck_space::character_art::PersonaArt>)) -> Vec<(Rect, Field)> {
    let mut out = Vec::new();
    let mut y = area.y;
    let row = t.size.row;
    match sel {
        Sel::Rig => {
            y += controls::section(d, t, area.x, y, area.w, "RIG", true);
            controls::row(d, t, area, &mut y, "subject", &stage.bundle.rig.subject);
            controls::row(d, t, area, &mut y, "tracks", &stage.bundle.rig.tracks.len().to_string());
            let moods = stage.bundle.rig.moods.keys().cloned().collect::<Vec<_>>().join(" ");
            if !moods.is_empty() {
                controls::row(d, t, area, &mut y, "moods", &moods);
            }
            let row = background_row(stage.bundle.rig.background.as_ref(), "its modules', else black");
            let (swatch, at) = background(d, t, area, &mut y, &row);
            // the first rect that has the pointer takes the press: the swatch before its row
            out.push((swatch, Field::BackgroundColour));
            out.push((at, Field::Background));
            let at = body(d, t, area, &mut y, stage.bundle.rig.body.as_ref().map(|b| b.model.as_str()));
            out.push((at, Field::Body));
            let at = policy(d, t, area, &mut y, stage.bundle.rig.policy.as_ref().map(|p| p.module.as_str()));
            out.push((at, Field::Policy));
            if let Some(art) = character {
                self::character(d, t, area, &mut y, art, &mut out);
            }
            if edits && line.shown {
                out.extend(presets(d, t, area, &mut y, line));
            }
            knobs(d, t, stage, (area, &mut y), None, hot, &mut out);
        }
        Sel::Track(id) => {
            y += controls::section(d, t, area.x, y, area.w, "TRACK", true);
            if let Some(track) = stage.bundle.rig.tracks.iter().find(|x| &x.id == id) {
                controls::row(d, t, area, &mut y, "name", &track.id);
                controls::row(d, t, area, &mut y, "instrument", &track.instrument);
                if edits && line.shown {
                    out.extend(presets(d, t, area, &mut y, line));
                } else {
                    controls::row(d, t, area, &mut y, "preset", track.preset.as_deref().unwrap_or("–"));
                }
                controls::row(d, t, area, &mut y, "gain", &crate::number(track.gain));
                controls::row(d, t, area, &mut y, "pan", &crate::number(track.pan));
                controls::row(d, t, area, &mut y, "mute", if track.mute { "on" } else { "off" });
                let armed = stage.monitor.is_armed(id);
                let a = controls::toggle(d, t, Rect { x: area.x, y: y + 2.0, w: d.advance(t.size.font) * 6.0, h: t.size.row - 4.0 }, "Arm", armed);
                out.push((a, Field::Arm));
                if armed {
                    d.text(a.x + a.w + t.size.pad, y + 5.0, t.size.small, "takes your hand · monitored", t.color.muted);
                }
                y += t.size.row;
                if let Some(why) = stage.silent.get(id) {
                    let small = t.size.small;
                    for line in deck_kit::editor::info::wrap(why, (area.w / d.advance(small)).max(8.0) as usize).into_iter().take(4) {
                        d.text(area.x, y, small, &line, t.color.danger);
                        y += small * 1.5;
                    }
                    y += t.size.pad;
                }
                if edits {
                    remove(d, t, area, &mut y, &mut out);
                }
            }
            knobs(d, t, stage, (area, &mut y), Some(id), hot, &mut out);
        }
        Sel::Part(spot) => {
            y += controls::section(d, t, area.x, y, area.w, "PART", true);
            let attach = stage.bundle.rig.attached.iter().find(|a| &a.spot == spot);
            let part = attach.and_then(deck_space::rig::body::Attached::subject).and_then(|subject| stage.carried_parts().get(subject));
            for (label, value) in part_facts(attach, part) {
                controls::row(d, t, area, &mut y, label, &value);
            }
        }
        Sel::Node(node) => {
            y += controls::section(d, t, area.x, y, area.w, "NODE", true);
            let id = stage.node_ids.get(*node).cloned().unwrap_or_default();
            controls::row(d, t, area, &mut y, "name", &id);
            controls::row(d, t, area, &mut y, "kind", stage.kind_name(*node));
            if edits && stage.ports.iter().any(|q| q.node == id && !q.track.is_empty()) {
                remove(d, t, area, &mut y, &mut out);
            }
            if let Some((_, _, address)) = stage.far(*node) {
                let top = y;
                let room = ((area.w - (area.w * 0.42).min(96.0)) / d.advance(t.size.font)).max(0.0) as usize;
                controls::row(d, t, area, &mut y, "address", &controls::fit(&address.to_string(), room));
                out.push((Rect { x: area.x, y: top, w: area.w, h: y - top }, Field::Address(*node)));
            }
            let params = stage.params(*node);
            if !params.is_empty() {
                y += controls::section(d, t, area.x, y, area.w, "PARAMETERS", false);
            }
            let pages = stage.kinds.get(*node).map_or(&[][..], |k| k.pages());
            if !pages.is_empty() {
                sections(d, t, (area, &mut y), *node, pages, &params, paging, hot, &mut out);
            }
            let on_a_page = |name: &str| pages.iter().any(|p| p.slots.contains(&Some(name)));
            for p in params.iter().filter(|p| !on_a_page(p.name)) {
                if y + row > area.y + area.h {
                    break;
                }
                let value = match &p.linked {
                    Some(from) => format!("< {from}"),
                    None => crate::number(p.value),
                };
                let f = if p.linked.is_some() { 0.0 } else { p.spec.norm(p.value) };
                let field = Field::Param(*node, p.port);
                let bar = controls::scrub(d, t, Rect { x: area.x, y, w: area.w, h: row }, p.name, &value, f, hot == Some(field));
                if p.linked.is_none() {
                    out.push((bar, field));
                }
                y += row;
            }
            let ports: Vec<&Port> = stage.ports.iter().filter(|q| q.node == id).collect();
            if !ports.is_empty() {
                y += controls::section(d, t, area.x, y, area.w, "PORTS", false);
                for p in ports {
                    if y + t.size.tree_row > area.y + area.h {
                        break;
                    }
                    port_line(d, t, area, &mut y, p);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_space::Background;

    /// the panel model on every holder: none says what plays instead, a colour carries its swatch, a video says it is black
    #[test]
    fn the_background_row_says_what_is_set() {
        assert_eq!(background_row(None, "its rigs', else black"), BackgroundRow { value: "none · its rigs', else black".into(), swatch: None, note: None });
        let colour = background_row(Some(&Background::colour("#000")), "x");
        assert_eq!((colour.value.as_str(), colour.swatch, colour.note), ("#000", Some([0.0; 3]), None));
        let image = background_row(Some(&Background::image("backgrounds/nave.webp")), "x");
        assert_eq!((image.value.as_str(), image.swatch), ("backgrounds/nave.webp", None));
        let video = background_row(Background::typed("loops/sky.webm").unwrap().as_ref(), "x");
        assert_eq!(video.note.as_deref(), Some(VIDEO_NOTE));
        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 10.0, y: 20.0, w: 300.0, h: 400.0 };
        let mut y = area.y;
        let (swatch, at) = background(&mut d, &t, area, &mut y, &video);
        assert_eq!((at.x, at.y, at.w), (10.0, 20.0, 300.0));
        assert!(at.has(swatch.x + 1.0, swatch.y + 1.0) && swatch.w < at.w, "the swatch sits in its row");
        assert!((at.h - t.size.tree_row).abs() < 1e-3, "the row is what a click types into");
        assert!(y > at.y + at.h, "its note under it");
    }

    #[test]
    fn the_preset_line_says_what_is_loaded_and_offers_save_once_dirty() {
        let mut l = PresetLine { names: vec!["soft".into(), "dirty".into()], ..Default::default() };
        assert_eq!((l.value().as_str(), l.buttons().len()), ("none · the working state", 1));
        l.loaded = Some(1);
        assert_eq!((l.value().as_str(), l.buttons().len()), ("dirty", 1), "clean: nothing to save");
        l.dirty = true;
        assert_eq!(l.value(), "dirty *");
        assert_eq!(l.buttons()[1], ("Save", Field::PresetSave));
        l.factory = true;
        assert_eq!(l.buttons()[1].0, "Save (derives)");
        l.over = false;
        assert_eq!((l.value().as_str(), l.buttons().len()), ("dirty * · factory", 1), "a track's: changed, saved as a new one only");
        (l.factory, l.over, l.as_new) = (false, true, false);
        assert_eq!(l.buttons(), [("Save", Field::PresetSave)], "a track's own one: written over");
        (l.loaded, l.none, l.none_text) = (None, true, "the instrument's own");
        assert_eq!((l.value().as_str(), l.buttons().len()), ("none · the instrument's own *", 0));
    }

    /// a track's or a member's PRESET line picks (none first, no Save) and marks the factory's and the pinned one
    #[test]
    fn the_one_preset_line_picks_none_and_marks_factory_and_pinned() {
        let mut l = PresetLine { names: vec!["soft".into()], none: true, saving: false, none_text: "the rig's own values", ..Default::default() };
        assert_eq!(l.value(), "none · the rig's own values");
        assert!(l.buttons().is_empty(), "a line that only picks has no Save");
        (l.loaded, l.factory, l.pinned) = (Some(0), true, true);
        assert_eq!(l.value(), "soft · factory · pinned");
    }

    /// #1144 UI3: a held preset the listing no longer names is still the value – its own identity marked "not
    /// listed", "none" not on while it plays; the whole list still opens so a pick can clear it
    #[test]
    fn a_held_preset_absent_from_the_listing_is_not_none() {
        let l = PresetLine { names: vec!["soft".into()], none: true, saving: false, none_text: "the instrument's own", held: Some("drone.base@0123456789abcdef".into()), pinned: true, factory: true, ..Default::default() };
        assert_eq!(l.value(), "drone.base@0123456789abcdef · factory · pinned · not listed");
        assert!(!l.on(usize::MAX), "the none row is not on while a preset still plays");
        assert!(!l.on(0), "no listed row is on either – the held one is not in it");
        assert_eq!(l.choices()[0], (usize::MAX, "none · the instrument's own".to_string()), "the clear route stays");

        // pinned yet still listed (another track may load the newest): the pin's version shows, no "not listed"
        let l = PresetLine { names: vec!["drone.base".into()], loaded: Some(0), none: true, saving: false, none_text: "the instrument's own", held: Some("drone.base@0123456789abcdef".into()), pinned: true, ..Default::default() };
        assert_eq!(l.value(), "drone.base@0123456789abcdef · pinned");
        assert!(l.on(0), "the listed row the pin still sits on is on");
        assert!(!l.on(usize::MAX));

        // a member's or kept rig preset the listing lost has no pin: its identity, unmarked
        let l = PresetLine { none: true, saving: false, none_text: "the rig's own values", held: Some("catpope.soft".into()), ..Default::default() };
        assert_eq!(l.value(), "catpope.soft · not listed");
        assert!(!l.pinned, "a rig preset knows no pin");

        // the field still draws and the menu opens the whole list to clear it
        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 140.0, h: 400.0 };
        let mut y = area.y;
        let hits = presets(&mut d, &t, area, &mut y, &l);
        assert!(hits.iter().any(|(_, f)| *f == Field::PresetMenu));
        assert!(!hits.iter().any(|(_, f)| *f == Field::PresetSave), "nothing to save over an unlisted one");
    }

    #[test]
    fn apply_view_load_replay_edit_ack_scope_and_explicit_clear() {
        use deck_space::rig::{Bundle, rig_preset::RigPreset};
        let mut bundle = Bundle::core("character.catpope").unwrap().unwrap();
        bundle.rig.tracks.iter_mut().find(|t| t.id == "voice").unwrap().preset = None;
        let preset = RigPreset::of_values(&bundle.rig.subject, "lost", std::collections::BTreeMap::from([
            ("voice:absent.gain".into(), 7.0), ("not-a-knob".into(), 9.0),
        ]), &[]);
        let (loaded, missing) = preset.load_report(&bundle);
        assert_eq!(loaded, bundle, "a valid no-op take is still accepted");
        let mut view = ApplyView::default();
        view.replace_replay(loaded.play(None, None).unwrap().report);
        view.load_missing(&preset.rig, &preset.id, missing.clone());
        assert_eq!(view.rows(&Sel::Rig, &preset.rig, Some(&preset.id)), missing);
        assert_eq!(view.rows(&Sel::Track("voice".into()), &preset.rig, Some(&preset.id)).len(), 1);
        assert!(view.rows(&Sel::Track("drone".into()), &preset.rig, Some(&preset.id)).is_empty());
        assert!(view.rows(&Sel::Rig, "another-rig", Some(&preset.id)).is_empty());
        assert!(view.rows(&Sel::Rig, &preset.rig, Some("another-preset")).is_empty());
        let (key, value) = deck_space::rig::rig_preset::values_of(&loaded).unwrap().into_iter().next().unwrap();
        let (track, path) = key.split_once(':').unwrap();
        let edited = loaded.value_set(track, path, value * 0.75).unwrap();
        for bundle in [&loaded, &edited, &edited] {
            let mut next = ApplyView::default();
            next.replace_replay(bundle.play(None, None).unwrap().report);
            next.carry_missing(&mut view);
            view = next;
            assert_eq!(view.rows(&Sel::Rig, &preset.rig, Some(&preset.id)).iter().filter(|e| e.reason == deck_space::rig::ApplyReason::Missing).count(), 2);
        }
        assert_eq!(view.rows(&Sel::Track("voice".into()), &preset.rig, Some(&preset.id))[0].knob_path().as_deref(), Some("voice_absent.gain"));
        for _ in ["pick", "undo", "source"] {
            view.load_missing(&preset.rig, &preset.id, missing.clone());
            view.clear_missing();
            assert!(view.rows(&Sel::Rig, &preset.rig, Some(&preset.id)).iter().all(|e| e.reason != deck_space::rig::ApplyReason::Missing));
        }
    }

    #[test]
    fn apply_rows_draw_core_values_without_control_hits_or_missing_zero() {
        use deck_space::rig::{ApplyEntry, ApplyReason, AppliedValue};
        let mut line = PresetLine { names: vec!["one".into()], loaded: Some(0), ..Default::default() };
        let (t, area) = (Tokens::default(), Rect { x: 0.0, y: 0.0, w: 800.0, h: 100.0 });
        let mut before = DrawList::new(0.6);
        let hits = presets(&mut before, &t, area, &mut 0.0, &line);
        line.rows = vec![
            ApplyEntry { track: Some("voice".into()), path: "voice.ratio".into(), requested: 99.0, reason: ApplyReason::OutOfRange, used: Some(AppliedValue::Scalar { value: 99.0 }), bounds: Some([1.0, 16.0]) },
            ApplyEntry { track: Some("voice".into()), path: "voice.index".into(), requested: 7.0, reason: ApplyReason::PolicyOwned, used: Some(AppliedValue::PolicyOutput { path: "policy.brightness".into() }), bounds: None },
            ApplyEntry { track: None, path: "vanished".into(), requested: 8.0, reason: ApplyReason::Missing, used: None, bounds: None },
        ];
        let original = line.clone();
        let mut draw = DrawList::new(0.6);
        let mut y = 0.0;
        assert_eq!(presets(&mut draw, &t, area, &mut y, &line), hits);
        assert_eq!(line, original, "rendering cannot change the controls or reports");
        let text = draw.prims().iter().filter_map(|p| match p {
            deck_kit::base::draw::Prim::Text { start, end, color, .. } if *color == t.color.warn => Some(draw.text_of(*start, *end)),
            _ => None,
        }).collect::<Vec<_>>().join(" ");
        assert!(text.contains(&format!("voice_voice.ratio: out of range — requested {} — used {} — bounds {} to {}", crate::number(99.0), crate::number(99.0), crate::number(1.0), crate::number(16.0))), "{text}");
        assert!(text.contains("used policy.brightness"), "{text}");
        assert!(text.ends_with(&format!("vanished: missing — requested {}", crate::number(8.0))), "{text}");
        assert!(!text.contains("used 0"));
        assert!(y > area.h, "all reports are measured beyond the visible band");
    }

    #[test]
    fn the_preset_select_lists_every_choice_at_any_width() {
        let names: Vec<String> = (1..=9).map(|i| format!("p{i}")).collect();
        let l = PresetLine { names, none: true, none_text: "the instrument's own", loaded: Some(6), ..Default::default() };
        let choices = l.choices();
        assert_eq!(choices.len(), 10, "none and all nine, not the six pills that fit");
        assert_eq!(choices[0], (usize::MAX, "none · the instrument's own".to_string()));
        assert_eq!(choices[7], (6, "p7".to_string()), "the seventh preset keeps its index for the dispatch");

        let (mut d, t) = (DrawList::new(0.6), Tokens::default());
        let area = Rect { x: 0.0, y: 0.0, w: 140.0, h: 400.0 };
        let mut y = area.y;
        let hits = presets(&mut d, &t, area, &mut y, &l);
        let menus: Vec<&(Rect, Field)> = hits.iter().filter(|(_, f)| *f == Field::PresetMenu).collect();
        assert_eq!(menus.len(), 1, "one select field however many presets");
        let r = menus[0].0;
        assert!(r.x >= area.x && r.x + r.w <= area.x + area.w && r.w > 0.0, "inside the narrow panel");
        assert!(hits.iter().any(|(_, f)| *f == Field::PresetSaveAs), "the Save-as pill unchanged");
        assert!(!hits.iter().any(|(_, f)| *f == Field::PresetSave), "clean: nothing to save over");

        // a line without a choice (no presets, no none) draws the field but offers no menu
        let empty = PresetLine::default();
        let mut y = area.y;
        let hits = presets(&mut DrawList::new(0.6), &t, area, &mut y, &empty);
        assert!(!hits.iter().any(|(_, f)| *f == Field::PresetMenu));
    }

    #[test]
    fn a_part_reads_its_spot_subject_body_height_and_instruments() {
        use deck_space::rig::body::{Attached, Body};
        let attach = Attached { rig: "rig:character.catpope".into(), spot: "top".into() };
        let mut part = deck_space::rig::Bundle::core("character.catpope").unwrap().unwrap();
        part.rig.body = Some(Body { model: "characters/head/head.glb".into(), height: Some(0.4), pores: Vec::new() });
        assert_eq!(part_facts(Some(&attach), Some(&part)), vec![
            ("subject", "character.catpope".to_string()),
            ("body", "characters/head/head.glb".to_string()),
            ("height", "0.4 m".to_string()),
            ("hangs at", "top".to_string()),
            ("instrument", "cathedral_voice · drone".to_string()),
        ]);
        // a spot the carrier's document no longer has, and part rigs the catalog has not got: each says so
        assert_eq!(part_facts(None, None).iter().map(|(_, v)| v.as_str()).collect::<Vec<_>>(), ["–"; 5]);
    }
}
