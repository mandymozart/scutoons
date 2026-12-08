//! The editor's floating panels (deck-kit `floats`): each workspace's set over the full-window stage, the size each
//! content asks for this frame (its own when it knows it, else what it drew the frame before), and where the viewer left
//! them – a per-viewer convenience in the editor's cache, one map per workspace. A panel is a view: hidden, a panel, on
//! the stage (deck-ui `stage`: one of the four layouts' cells) or full screen; the panels are painted in their order,
//! the last touched on top.
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::floats::{self, Chrome, Corner, Floats, Metrics, Place, Shown, Spec, View};
use deck_ui::stage::{StageState, ViewState};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

const fn spec(id: &'static str, name: &'static str, icon: &'static str, about: &'static str, place: Place) -> Spec {
    Spec { id, name, icon, about, place, essential: false, inline: false }
}

const TL: Corner = Corner::TopLeft;
const TR: Corner = Corner::TopRight;
const BL: Corner = Corner::BottomLeft;
const BR: Corner = Corner::BottomRight;

// the panels every view has alike, defined once
const LOG: Spec = spec("log", "Log", "entry", "Every message, newest first, and the technical log: filter, find, copy all, save as a file.", Place::at(BR, 0.0, 0.0).closed());
const HISTORY: Spec = spec(crate::history_panel::PANEL, "History", "clock", "The open rig's, scene's, show's or module's saved steps: who, when, what changed; revert one or go back to a point, always asked first.", Place::at(TR, 0.0, 0.0).closed());
const SETTINGS_PANEL: Spec = spec("settings", "Settings", "settings", "Day or night, motion & feedback, sound and the UI size: this machine's, remembered.", Place::at(TR, 0.0, 0.0).closed());

// The order is the order of growth: an earlier panel leaves a later one the room it asks for, so the ones whose content
// scrolls well come first and the ones of a fixed size last.
/// the stage editor's: a Scene tab and a character's Asset tab
pub const BUILD: [Spec; 11] = [
    spec("tree", "Rig", "tree", "The rig, its tracks and their nodes. In Wire a click goes to that level.", Place::at(TL, 0.0, 0.0)),
    spec("library", "Library", "grid", "The toon's things and files by place: modules and instruments drop on the stage as a track; a click steps into a thing, a double click opens it.", Place::at(BL, 0.0, 0.0)),
    spec("inspector", "Inspector", "inspector", "What is selected: its values as scrub numbers; the rig picker and Save.", Place::at(TR, 0.0, 0.0)).essential(),
    spec("audio", "Audio", "activity", "The sound card, its inputs and outputs, the map and the test tones.", Place::at(BL, 740.0, 0.0).folded()),
    spec("info", "Info", "info", "What is under the pointer: its name and what it does.", Place::at(BL, 450.0, 0.0)),
    spec("mixer", "Mixer", "sliders", "One strip per track at the level of the tree shown; inside a track its gains.", Place::at(BR, 0.0, 0.0)),
    spec("dop", "Camera tools", "dop-camera", "The scene's camera: its lens, its shots, the moves between them and the trolley track.", IN_COLUMN),
    spec(TOOLS, "Tools", "tool", "The stage's tools: the tool in hand, the view, grid & snap, framing – what this view offers.", TOP_CENTRE).inline().essential(),
    HISTORY,
    LOG,
    SETTINGS_PANEL,
];

pub const TOOLS: &str = "tools";
pub const DOP: &str = "dop";

/// Build's Tools until the viewer moves them by the grip: the stage's top centre. The kit's places hang from a corner,
/// so a `dx` no drag leaves (`release` keeps it ≥ 0) marks it, and each layout centres the pill in that frame's room.
pub const TOP_CENTRE: Place = Place::at(TL, -1.0, 0.0);

/// Build's Camera tools until the viewer moves them: under the view gizmo, the two one column in the stage's free space
/// (`floats::clear_top_corner`). Marked like `TOP_CENTRE`; the layout resolves it each frame.
pub const IN_COLUMN: Place = Place::at(TR, -1.0, 0.0);

/// the Camera tools' default before the column: old caches keep it as if the viewer had put it there
pub(crate) const OLD_DOP_DEFAULT: Place = Place::at(TL, 340.0, 0.0);

/// whether a kept Camera tools place is the old default (folded or closed alike): not a place the viewer gave
pub(crate) fn old_dop_default(p: &Place) -> bool {
    Place { collapsed: false, closed: false, ..*p } == OLD_DOP_DEFAULT
}

/// the view gizmo's size (logical px)
pub const GIZMO: (f32, f32) = (80.0, 80.0);

fn centred(p: &Place) -> bool {
    p.dx < 0.0
}

/// a Show tab's: authoring and running at once – the rows band is the cue matrix (a row's ▶ fires it, a cell's ▶ launches
/// it by hand); Next, Stage now and Session are the optional panels of a running show
pub const SHOW: [Spec; 14] = [
    spec("outline", "Outline", "nodes", "The conductors, the roles this one gives out and the rows of the document shown.", Place::at(TL, 0.0, 0.0)),
    spec("inspector", "Inspector", "inspector", "The row, the role or the cells selected; Load, Flash and Save.", Place::at(TR, 0.0, 0.0)).essential(),
    spec("sheet", "Sheet", "layers", "The sheet open: cues, problems, who is here, the session, the vote, a picker or the flash list.", Place::at(TL, 320.0, 0.0)).essential(),
    spec("nodes", "Spores", "node", "What comes from far, the cells of the row and what the row sends, over the stage.", Place::at(TL, 320.0, 0.0)),
    spec("library", "Library", "grid", "The toon's things and files by place: drag a scene, character, item or place onto a cell; a click steps into a thing, a double click opens it as a tab.", Place::at(BR, 0.0, 0.0)),
    spec("rows", "Rows", "list", "The rows of the show: what fires each one and every column's cell; a row's ▶ fires it, a cell's ▶ launches it.", Place::at(BL, 0.0, 0.0)).essential(),
    spec("session", "Session", "activity", "This conductor, its seats, the linked readers, the vote and the outlets.", Place::at(TL, 0.0, 0.0).closed()),
    spec("now", "Stage now", "eye", "What plays on each outlet now.", Place::at(TL, 320.0, 0.0).closed()),
    spec("info", "Info", "info", "What is under the pointer: its name and what it does.", Place::at(BR, 440.0, 0.0).folded()),
    spec("next", "Next", "play", "The suggestion with GO and Drop, else GO; the seats.", Place::at(TR, 360.0, 0.0).closed()),
    spec("tools", "Tools", "tool", "The stage's tools: the tool in hand, the view, grid & snap, framing – what this view offers.", Place::at(TR, 380.0, 0.0)).inline(),
    HISTORY,
    LOG,
    SETTINGS_PANEL,
];

pub const MODULE: [Spec; 9] = [
    spec("library", "Library", "grid", "The catalog's modules with their previews: a click opens one's working copy.", Place::at(TL, 0.0, 0.0)),
    spec("drives", "Drives", "activity", "What the module drives while it plays: each control output as a lamp, its value and its trace.", Place::at(BL, 0.0, 200.0).closed()),
    spec("module", "Module", "code", "The module open: its working copy, Open in editor, Build, its parameters.", Place::at(TR, 0.0, 0.0)).essential(),
    spec("problems", "Problems", "alert", "The last build's problems: a click opens the code there.", Place::at(BL, 0.0, 0.0)),
    spec("info", "Info", "info", "What is under the pointer: its name and what it does.", Place::at(BR, 0.0, 0.0).folded()),
    spec("tools", "Tools", "tool", "The stage's tools: the tool in hand, the view, grid & snap, framing – what this view offers.", Place::at(TR, 420.0, 0.0)).inline(),
    HISTORY,
    LOG,
    SETTINGS_PANEL,
];

/// A tab kind's Play preset before the viewer changed it: the panels that do nothing while playing close, the ones
/// that play open where they are put.
pub struct PlaySet {
    pub kind: &'static str,
    pub closes: &'static [&'static str],
    pub opens: &'static [(&'static str, Place)],
}

/// a Scene or Asset tab playing: the tree's edits, the Library's drops and History's steps are dropped on Stop; only a
/// scene has a camera to work
pub const BUILD_PLAY: [PlaySet; 2] = [
    PlaySet {
        kind: "scene",
        closes: &["tree", crate::library::PANEL, crate::history_panel::PANEL],
        opens: &[("dop", Place::at(TL, 0.0, 0.0)), ("mixer", Place::at(BL, 0.0, 0.0)), ("info", Place::at(BR, 0.0, 0.0))],
    },
    PlaySet { kind: "asset", closes: &["tree", crate::library::PANEL, crate::history_panel::PANEL, "dop"], opens: &[("mixer", Place::at(BL, 0.0, 0.0)), ("info", Place::at(BR, 0.0, 0.0))] },
];

/// a module playing: what it drives shows, the catalog and History rest
pub const MODULE_PLAY: [PlaySet; 1] = [PlaySet { kind: "module", closes: &[crate::library::PANEL, crate::history_panel::PANEL], opens: &[("drives", Place::at(BL, 0.0, 200.0))] }];

/// Play's places over Edit's `edit`: the preset's panels closed and opened, the rest where Edit has them
pub fn play_preset(edit: &BTreeMap<String, Place>, set: &PlaySet) -> BTreeMap<String, Place> {
    let mut p = edit.clone();
    for id in set.closes {
        if let Some(place) = p.get_mut(*id) {
            place.closed = true;
        }
    }
    for (id, place) in set.opens {
        p.insert((*id).to_string(), *place);
    }
    p
}

/// a running show's panels in a Show tab: closed until the show goes live (or the panel list opens one)
pub const OPTIONAL: [&str; 3] = ["session", "now", "next"];

/// Home's (also a workspace opened empty, which draws as Home): what every view has, and the Library that ☰ Open … and
/// Search show – closed until one of them opens it (#1189)
pub const HOME: [Spec; 3] = [
    LOG,
    SETTINGS_PANEL,
    spec(crate::library::PANEL, "Library", "grid", "The toon's things and files by place: a click steps into a thing, a double click opens it in its tab.", Place::at(BL, 0.0, 0.0).closed()),
];

/// a content height before it was ever drawn: as tall as the room lets it be, the next frame its own
const UNMEASURED: f32 = 10_000.0;
/// the library before it was drawn: a row of cards; it grows to its own height the next frame
const LIBRARY_START: f32 = 240.0;

/// a panel's content being drawn this frame (from `open` to `close`)
pub struct Open {
    pub id: &'static str,
    /// where to draw: the visible width, the content's own height, moved up by the scroll
    pub area: Rect,
    view: View,
    /// where its ground began, and its content
    start: usize,
    prims: usize,
    hits: usize,
}

impl Open {
    /// The viewport for content that fits itself, such as the Spores canvas.
    pub fn visible_area(&self) -> Rect {
        self.view.content
    }
}

/// one workspace's panels
pub struct Panels {
    pub floats: Floats,
    measured: HashMap<&'static str, f32>,
    /// the panels that said their height this frame; the others draw without an end and are measured
    known: Vec<&'static str>,
    grew: bool,
    /// the settings panel's content size (laid out with the workspace's own unless it is closed)
    pub settings: Option<(f32, f32)>,
    /// the tools pill's content size (tools.rs)
    pub tools: Option<(f32, f32)>,
    /// the workspace's Play presets, one per tab kind that plays
    play: &'static [PlaySet],
    /// Play shows for this tab kind; Edit's places kept aside until Stop
    playing: Option<(String, BTreeMap<String, Place>)>,
    /// Play's places per tab kind as the viewer left them
    plays: BTreeMap<String, BTreeMap<String, Place>>,
    /// the views on the stage and the one full screen (the editor's session holds them per workspace)
    pub stage: StageState,
    pub full: Option<String>,
    /// the places nothing may cover, as the last layout had them
    pub fixed: Vec<Rect>,
    /// a workspace with the view gizmo: its size; the layout finds it a place (with the Camera tools under it)
    pub gizmo: Option<(f32, f32)>,
    /// where the last layout put the view gizmo
    pub gizmo_at: Option<Rect>,
    /// this frame's panels as drawn: each one's range of the draw list
    drawn: RefCell<Vec<(&'static str, usize, usize)>>,
}

/// the settings have a main menu line of their own, so the menu's panel list leaves them out
pub const SETTINGS: &str = "settings";

impl Panels {
    pub fn new(specs: &[Spec]) -> Panels {
        Panels { floats: Floats::new(specs), measured: HashMap::from([(crate::library::PANEL, LIBRARY_START)]), known: Vec::new(), grew: false, settings: None, tools: None, play: &[], playing: None, plays: BTreeMap::new(), stage: StageState::default(), full: None, fixed: Vec::new(), gizmo: None, gizmo_at: None, drawn: RefCell::new(Vec::new()) }
    }

    /// a workspace that plays: Play shows its tab kind's own preset, remembered per tab kind
    pub fn with_play(specs: &[Spec], sets: &'static [PlaySet]) -> Panels {
        Panels { play: sets, ..Panels::new(specs) }
    }

    /// the tab kind whose Play preset shows, if one does
    pub fn play_kind(&self) -> Option<&str> {
        self.playing.as_ref().map(|(k, _)| k.as_str())
    }

    /// The panels as the mode wants them: Play for tab kind `kind` (its places as the viewer left them, else the preset
    /// over Edit's), or Edit (none, or a kind without Play) – Play's places kept for its kind, Edit's back. True when
    /// they changed.
    pub fn show_mode(&mut self, kind: Option<&str>) -> bool {
        let set = kind.and_then(|k| self.play.iter().find(|s| s.kind == k));
        if self.play_kind() == set.map(|s| s.kind) {
            return false;
        }
        if let Some((was, edit)) = self.playing.take() {
            self.plays.insert(was, self.floats.places());
            self.floats.restore(&edit);
        }
        if let Some(set) = set {
            let edit = self.floats.places();
            let play = self.plays.get(set.kind).cloned().unwrap_or_else(|| play_preset(&edit, set));
            self.floats.restore(&play);
            self.playing = Some((set.kind.to_string(), edit));
        }
        true
    }

    /// the places to keep under `name`: Edit's (also while Play shows), Play's per tab kind under `name.play.<kind>`
    pub fn remember(&self, name: &str, all: &mut Remembered) {
        let now = self.floats.places();
        let kind = self.play_kind();
        all.insert(name.to_string(), self.playing.as_ref().map_or_else(|| now.clone(), |(_, edit)| edit.clone()));
        for (k, p) in self.plays.iter().filter(|(k, _)| Some(k.as_str()) != kind) {
            all.insert(format!("{name}.play.{k}"), p.clone());
        }
        if let Some(k) = kind {
            all.insert(format!("{name}.play.{k}"), now);
        }
    }

    /// the places kept under `name`: Edit's shown, Play's per tab kind for when it plays
    pub fn recall(&mut self, name: &str, all: &Remembered) {
        if let Some(p) = all.get(name) {
            let mut p = p.clone();
            if let Some(dop) = p.get_mut(DOP).filter(|d| old_dop_default(d)) {
                *dop = Place { collapsed: dop.collapsed, closed: dop.closed, ..IN_COLUMN };
            }
            self.floats.restore(&p);
        }
        let prefix = format!("{name}.play.");
        self.plays = all.iter().filter_map(|(k, p)| Some((k.strip_prefix(prefix.as_str())?.to_string(), p.clone()))).collect();
    }

    /// The button let go over the panels (`Floats::release`). A plain click on the Camera tools' head keeps their place as
    /// it was, so a column place is not taken for the viewer's.
    pub fn release(&mut self) -> bool {
        let kept = self.floats.moving().filter(|id| *id == DOP && !self.floats.travelled()).and_then(|id| self.floats.places().get(id).copied());
        let released = self.floats.release();
        if let Some(was) = kept {
            let now = self.floats.places()[DOP];
            self.floats.restore(&BTreeMap::from([(DOP.to_string(), Place { collapsed: now.collapsed, closed: now.closed, ..was })]));
        }
        released
    }

    /// the panels that close, and whether each is open
    #[cfg(test)]
    pub fn listed(&self) -> Vec<(&'static str, &'static str, bool)> {
        self.floats.closable().into_iter().filter(|(s, _)| s.id != SETTINGS).map(|(s, open)| (s.id, s.name, open)).collect()
    }

    /// an open panel closes, a closed one comes back open
    #[cfg(test)]
    pub fn flip(&mut self, id: &str) {
        if self.floats.closed(id) {
            self.floats.reopen(id);
        } else {
            self.floats.close(id);
        }
    }

    /// the room for panels in a window `size` under a toolbar ending at `top`
    pub fn room(size: (f32, f32), top: f32, gap: f32) -> Rect {
        Rect { x: gap, y: top + gap, w: (size.0 - 2.0 * gap).max(1.0), h: (size.1 - top - 2.0 * gap).max(1.0) }
    }

    /// a panel's state as a view
    pub fn view_state(&self, id: &str) -> ViewState {
        if self.full.as_deref() == Some(id) {
            ViewState::Full
        } else if self.stage.has(id) {
            ViewState::Stage
        } else if self.floats.closed(id) {
            ViewState::Hidden
        } else {
            ViewState::Panel
        }
    }

    /// a panel put in a state: hidden closes it (an essential one only folds), the others open it; on the stage it takes
    /// a free cell (or the layout grows), full screen it takes the whole
    pub fn set_view(&mut self, id: &str, state: ViewState) {
        if state == ViewState::Hidden {
            if !self.floats.close(id) {
                self.floats.set_collapsed(id, true);
            }
        } else {
            self.floats.reopen(id);
        }
        self.stage = if state == ViewState::Stage { self.stage.add(id) } else { self.stage.without(id) };
        if state == ViewState::Full {
            self.full = Some(id.to_string());
        } else if self.full.as_deref() == Some(id) {
            self.full = None;
        }
    }

    /// every panel as a view: its id, name, icon and state (the ☰ Views)
    pub fn views(&self) -> Vec<(&'static str, &'static str, &'static str, ViewState)> {
        self.floats.all().into_iter().filter(|s| s.id != SETTINGS && !s.inline).map(|s| (s.id, s.name, s.icon, self.view_state(s.id))).collect()
    }

    /// the panel dragged off the stage this frame, if one was: the stage forgets it
    pub fn take_left_stage(&mut self) -> Option<&'static str> {
        let id = self.floats.left_stage()?;
        self.stage = self.stage.without(id);
        if self.full.as_deref() == Some(id) {
            self.full = None;
        }
        Some(id)
    }

    /// the panels as their order paints them, the last touched on top (after every panel of the frame is drawn)
    pub fn restack(&self, d: &mut DrawList) {
        let mut drawn = self.drawn.borrow_mut();
        let order = self.floats.paint_order();
        let mut parts: Vec<(&'static str, usize, usize)> = order.iter().filter_map(|id| drawn.iter().find(|(d, ..)| d == id).copied()).collect();
        parts.retain(|(_, a, b)| b > a);
        let ranges: Vec<(usize, usize)> = parts.iter().map(|p| (p.1, p.2)).collect();
        let before = d.prims().len();
        d.restack(&ranges);
        let mut sorted = ranges.clone();
        sorted.sort_unstable();
        // restack moved the parts in paint order to the start of their span (unless they already lay so): their places now
        if sorted != ranges && !sorted.windows(2).any(|w| w[0].1 > w[1].0) && d.prims().len() == before {
            let mut at = sorted.first().map_or(0, |r| r.0);
            for (id, a, b) in parts {
                if let Some(e) = drawn.iter_mut().find(|e| e.0 == id) {
                    *e = (id, at, at + (b - a));
                }
                at += b - a;
            }
        }
    }

    /// where panel `id` lies in the draw list this frame (after `restack`)
    pub fn drawn_range(&self, id: &str) -> Option<(usize, usize)> {
        self.drawn.borrow().iter().find(|e| e.0 == id).map(|e| (e.1, e.2))
    }

    /// the box a panel taken full fills: the window less the kit's margin, the bar's place too (RULES H15)
    pub fn full_box(size: (f32, f32), margin: f32) -> Rect {
        Rect { x: margin, y: margin, w: (size.0 - 2.0 * margin).max(1.0), h: (size.1 - 2.0 * margin).max(1.0) }
    }

    /// this frame's layout: the panels shown, each with its content's width and – when it knows it – height (else the
    /// height it drew last frame); places nothing may cover
    pub fn layout(&mut self, d: &DrawList, t: &Tokens, (size, top): ((f32, f32), f32), fixed: &[Rect], shown: &[(&'static str, f32, Option<f32>)]) {
        let m = Metrics::of(t, d);
        self.fixed = fixed.to_vec();
        self.floats.measure_names(|name| d.sans_width(t.size.font, name));
        let extra = self.settings.map(|(w, h)| (SETTINGS, w, Some(h))).into_iter().chain(self.tools.map(|(w, h)| ("tools", w, Some(h)))).chain([(crate::log::PANEL, crate::log::WIDTH, None), (HISTORY.id, crate::history_panel::WIDTH, None)]);
        let shown: Vec<(&'static str, f32, Option<f32>)> = shown.iter().copied().chain(extra).collect();
        self.known = shown.iter().filter(|(_, _, h)| h.is_some()).map(|(id, ..)| *id).collect();
        let shown: Vec<Shown> = shown.iter().map(|&(id, w, h)| Shown { id, content: (w, h.unwrap_or_else(|| self.measured.get(id).copied().unwrap_or(UNMEASURED))) }).collect();
        let whole = size;
        // the status bar keeps the bottom edge
        let size = (size.0, size.1 - deck_kit::editor::status::reserve(t));
        let mut room = Self::room(size, top, m.gap);
        self.drawn.borrow_mut().clear();
        // a view taken full is a box on the overlay level, alone; the views on the stage fill their cells, a gap apart
        let full = self.full.as_deref().and_then(|f| shown.iter().find(|s| s.id == f)).map(|s| s.id);
        let (cells, shown): (Vec<(&str, Rect)>, Vec<Shown>) = match full {
            Some(f) => {
                room = Self::full_box(whole, m.gap);
                (vec![(f, room)], shown.into_iter().filter(|s| s.id == f).collect())
            }
            None => {
                let half = m.gap * 0.5;
                let cells = self.stage.slot_rects(room).into_iter().filter_map(|(_, v, r)| Some((shown.iter().find(|s| Some(s.id) == v)?.id, Rect { x: r.x + half, y: r.y + half, w: r.w - m.gap, h: r.h - m.gap }))).collect();
                (cells, shown)
            }
        };
        let cells: Vec<(&str, Rect)> = cells.into_iter().map(|(id, r)| (id, Rect { x: r.x.max(room.x), y: r.y.max(room.y), w: r.w.min(room.w), h: r.h.min(room.h) })).collect();
        self.floats.set_stage(&cells);
        let tools = self.floats.places().get(TOOLS).copied().filter(centred);
        let dop = self.floats.places().get(DOP).copied().filter(centred);
        self.gizmo_at = None;
        if tools.is_none() && self.gizmo.is_none() {
            return self.floats.layout(room, fixed, &shown, m);
        }
        // the Camera tools hang under the gizmo while the viewer has not put them anywhere
        let in_column = self.gizmo.is_some() && dop.is_some() && full.is_none() && !self.floats.staged(DOP) && shown.iter().any(|s| s.id == DOP);
        let mut tools_w = self.floats.view(TOOLS).map_or(0.0, |v| v.whole.w);
        // the Camera tools as large as their content asks, else as short as a panel gets (their content then scrolls)
        let dop_sizes = {
            let content = shown.iter().find(|s| s.id == DOP).map_or((0.0, 0.0), |s| s.content);
            let (w, h) = match self.floats.view(DOP).filter(|v| v.collapsed) {
                Some(pill) => (pill.whole.w, pill.whole.h),
                None => m.frame(content),
            };
            let w = w.min(room.w);
            [(w, h.min(room.h)), (w, h.min(m.head + m.min.1))]
        };
        // the Tools' place is resolved from the width laid out last frame, laid out again only when it changed
        for _ in 0..2 {
            let mut resolved = BTreeMap::new();
            if let Some(marker) = tools {
                resolved.insert(TOOLS.to_string(), Place { dx: ((room.w - tools_w) * 0.5).max(0.0), ..marker });
            }
            self.floats.restore(&resolved);
            let mut fixed_now = fixed.to_vec();
            if let Some(g) = self.gizmo {
                // the gizmo (and the Camera tools under it) take the free space the other panels leave, from the top right
                let others: Vec<Shown> = shown.iter().filter(|s| !(in_column && s.id == DOP)).copied().collect();
                self.floats.layout(room, fixed, &others, m);
                let around: Vec<Rect> = fixed.iter().copied().chain(others.iter().filter_map(|s| self.floats.view(s.id)).map(|v| v.whole)).collect();
                let column = |(w, h): (f32, f32)| if in_column { (g.0.max(w), g.1 + m.gap + h) } else { g };
                let free = dop_sizes.iter().find_map(|s| Some((floats::clear_top_corner(column(*s), &around, room, m.gap)?, s.0)));
                // nowhere free: the top right corner, over what lies there
                let (c, dop_w) = free.unwrap_or_else(|| {
                    let (w, h) = column(dop_sizes[1]);
                    (Rect { x: room.x + room.w - w, y: room.y, w, h }, dop_sizes[1].0)
                });
                let gizmo = Rect { x: c.x + c.w - g.0, y: c.y, w: g.0, h: g.1 };
                if let Some(marker) = dop.filter(|_| in_column) {
                    resolved.insert(DOP.to_string(), Place { corner: TL, dx: c.x + c.w - dop_w - room.x, dy: gizmo.y + gizmo.h + m.gap - room.y, ..marker });
                    self.floats.restore(&resolved);
                }
                fixed_now.push(gizmo);
                self.gizmo_at = Some(gizmo);
            }
            self.floats.layout(room, &fixed_now, &shown, m);
            self.fixed = fixed_now;
            let now = self.floats.view(TOOLS).map_or(tools_w, |v| v.whole.w);
            let same = (now - tools_w).abs() < 0.5;
            tools_w = now;
            if same {
                break;
            }
        }
        let markers: BTreeMap<String, Place> = [(TOOLS, tools), (DOP, dop)].into_iter().filter_map(|(id, p)| Some((id.to_string(), p?))).collect();
        self.floats.restore(&markers);
    }

    /// a panel's ground and chrome; open, the content's place (`hits` = how many places were pressed before it): a
    /// content measured draws without an end, so a list shows all of itself and the next frame knows its height
    pub fn open(&self, d: &mut DrawList, t: &Tokens, id: &'static str, pointer: (f32, f32), hits: usize) -> Option<Open> {
        let view = self.floats.view(id)?;
        let spec = self.floats.spec(id)?;
        let start = d.prims().len();
        // a panel under another shows no pointer on its chrome
        let pointer = if self.floats.covered(id, pointer.0, pointer.1) { (f32::NAN, f32::NAN) } else { pointer };
        floats::begin(d, t, spec, &view, pointer);
        if view.collapsed {
            self.drawn.borrow_mut().push((id, start, d.prims().len()));
            return None;
        }
        let mut area = self.floats.content(id)?;
        if !self.known.contains(&id) {
            area.h = UNMEASURED;
        }
        Some(Open { id, area, view, start, prims: d.prims().len(), hits })
    }

    /// whether a measured content came out taller than its panel was laid out for (once asked, false again): what
    /// was drawn after it is laid out again, so a row just added shows and answers in the same frame
    pub fn take_grew(&mut self) -> bool {
        std::mem::take(&mut self.grew)
    }

    /// the content drawn: its height is kept for the next frame, its places cut to what shows
    pub fn close<H>(&mut self, d: &mut DrawList, o: Open, hits: &mut Vec<(Rect, H)>) {
        if let Some(e) = d.extent(o.prims) {
            let h = (e.y + e.h - o.area.y).max(0.0) + 1.0;
            if !self.known.contains(&o.id) && h > self.measured.get(o.id).copied().unwrap_or(UNMEASURED) + 0.5 && o.view.over <= 0.0 {
                self.grew = true;
            }
            self.measured.insert(o.id, h);
        }
        floats::clip_hits(&o.view, hits, o.hits);
        floats::clip_hits_under(&self.floats.above(o.id), hits, o.hits);
        floats::end(d, &o.view);
        self.drawn.borrow_mut().push((o.id, o.start, d.prims().len()));
    }

    /// the panels' chrome (handles, chevrons) and grounds, so the stage under them takes no press
    pub fn grounds(&self, ids: &[&'static str]) -> Vec<Rect> {
        ids.iter().filter_map(|id| self.floats.view(id)).map(|v| v.whole).collect()
    }
}

/// the pointer over the panels: a grab on a handle or a panel in the hand, an edge's arrows on its grip or while it resizes
pub fn cursor(f: &Floats, (x, y): (f32, f32)) -> winit::window::CursorIcon {
    use winit::window::CursorIcon as C;
    let edge = f.resizing().or_else(|| if f.dragging() { None } else { f.chrome_at(x, y).and_then(|(_, c)| if let Chrome::Edge(e) = c { Some(e) } else { None }) });
    match edge.map(|e| (e.x, e.y)) {
        Some((0, _)) => C::NsResize,
        Some((_, 0)) => C::EwResize,
        Some((x, y)) if x == y => C::NwseResize,
        Some(_) => C::NeswResize,
        None if f.dragging() || matches!(f.chrome_at(x, y), Some((_, Chrome::Handle))) => C::Grab,
        None => C::Default,
    }
}

/// every workspace's places, as the cache keeps them
pub type Remembered = BTreeMap<String, BTreeMap<String, Place>>;

pub fn load(file: &Path) -> Remembered {
    std::fs::read_to_string(file).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(file: &Path, all: &Remembered) {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    if let Ok(s) = serde_json::to_string_pretty(all) {
        std::fs::write(file, s).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn workspaces() -> [(&'static str, &'static [Spec]); 4] {
        [("build", &BUILD), ("module", &MODULE), ("show", &SHOW), ("live", &SHOW)]
    }

    /// what each workspace's panels ask for on a typical frame (the sheet and its twin are never shown together)
    fn typical(name: &str) -> Vec<(&'static str, f32, Option<f32>)> {
        match name {
            "build" => vec![("tree", 220.0, Some(200.0)), ("library", 412.0, Some(300.0)), ("inspector", 280.0, Some(900.0)), ("audio", 300.0, Some(500.0)), ("info", 260.0, Some(100.0)), ("mixer", 560.0, Some(112.0))],
            "module" => vec![("library", 412.0, Some(400.0)), ("module", 360.0, Some(700.0)), ("problems", 700.0, Some(200.0)), ("info", 260.0, Some(100.0))],
            "show" => vec![("outline", 280.0, Some(500.0)), ("inspector", 320.0, Some(1200.0)), ("nodes", 760.0, Some(360.0)), ("library", 412.0, Some(220.0)), ("rows", 900.0, Some(160.0)), ("info", 260.0, Some(100.0))],
            // a running show with its optional panels open (the node view gives them its room)
            _ => vec![("outline", 280.0, Some(300.0)), ("inspector", 320.0, Some(600.0)), ("rows", 1000.0, Some(200.0)), ("session", 220.0, Some(400.0)), ("now", 700.0, Some(90.0)), ("info", 260.0, Some(100.0)), ("next", 320.0, Some(300.0))],
        }
    }

    #[test]
    fn every_panel_has_an_icon_of_the_kit_and_an_id_of_its_own() {
        for (name, specs) in workspaces() {
            for s in specs {
                assert!(deck_kit::editor::icons::has(s.icon), "{name}: {} has no icon {}", s.id, s.icon);
                assert!(!s.about.is_empty(), "{name}: {} says what it is", s.id);
            }
            let mut ids: Vec<&str> = specs.iter().map(|s| s.id).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), specs.len(), "{name}: ids are unique");
            assert!(specs.iter().any(|s| s.id == "info"), "{name}: the info is one of its panels");
        }
    }

    #[test]
    fn each_workspace_lays_out_its_own_panels_apart_on_every_window_size_and_the_log_on_top() {
        let (t, d) = (Tokens::default(), DrawList::new(0.6));
        for (name, specs) in workspaces() {
            for size in [(1920.0, 1080.0), (1600.0, 900.0), (1280.0, 720.0), (1024.0, 640.0)] {
                let mut p = Panels::new(specs);
                p.tools = Some((8.0 * t.size.row, t.size.row));
                p.floats.reopen(crate::log::PANEL);
                for id in OPTIONAL.iter().filter(|_| name == "live") {
                    p.floats.reopen(id);
                }
                let mut shown = typical(name);
                p.layout(&d, &t, (size, 52.0), &[], &shown);
                shown.extend([("tools", 0.0, None), (crate::log::PANEL, 0.0, None)]);
                let room = Panels::room(size, 52.0, t.size.gap);
                let rects: Vec<Rect> = shown.iter().map(|(id, ..)| p.floats.view(id).unwrap().whole).collect();
                for (i, a) in rects.iter().enumerate() {
                    assert!(a.x >= room.x - 0.01 && a.y >= room.y - 0.01 && a.x + a.w <= room.x + room.w + 0.01 && a.y + a.h <= room.y + room.h + 0.01, "{name} {size:?}: {} inside", shown[i].0);
                    // the Log and a show's optional panels open where they were put, and a window narrower than the defaults were made for lays them over
                    // each other: inside the walls is all
                    let later = |id: &str| id == crate::log::PANEL || OPTIONAL.contains(&id);
                    if later(shown[i].0) || size.0 < 1280.0 {
                        continue;
                    }
                    for (j, b) in rects.iter().enumerate().skip(i + 1).filter(|(j, _)| !later(shown[*j].0)) {
                        let g = t.size.gap - 0.01;
                        let apart = a.x + a.w + g <= b.x || b.x + b.w + g <= a.x || a.y + a.h + g <= b.y || b.y + b.h + g <= a.y;
                        assert!(apart, "{name} {size:?}: {} {a:?} and {} {b:?}", shown[i].0, shown[j].0);
                    }
                }
            }
        }
    }

    #[test]
    fn a_content_takes_the_height_it_drew_the_frame_before() {
        let t = Tokens::default();
        let mut d = DrawList::new(0.6);
        let mut p = Panels::new(&BUILD);
        let shown = [("tree", 220.0, None)];
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        assert!(p.floats.view("tree").unwrap().whole.h > 700.0, "unmeasured: all the room");
        let mut hits: Vec<(Rect, ())> = Vec::new();
        let o = p.open(&mut d, &t, "tree", (0.0, 0.0), 0).unwrap();
        d.rect(o.area.x, o.area.y, 10.0, 120.0, [1.0; 4]);
        p.close(&mut d, o, &mut hits);
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        let v = p.floats.view("tree").unwrap();
        assert!((v.content.h - 121.0).abs() < 1e-3, "the rows it drew");
        assert_eq!(v.over, 0.0);
    }

    #[test]
    fn each_workspace_keeps_its_essentials_and_lists_the_rest() {
        let essentials = |specs: &[Spec]| specs.iter().filter(|s| s.essential).map(|s| s.id).collect::<Vec<_>>();
        assert_eq!(essentials(&BUILD), ["inspector", "tools"]);
        assert_eq!(essentials(&MODULE), ["module"]);
        assert_eq!(essentials(&SHOW), ["inspector", "sheet", "rows"]);
        for (name, specs) in workspaces() {
            let p = Panels::new(specs);
            let listed = p.listed();
            assert!(listed.iter().all(|(id, ..)| !specs.iter().any(|s| s.id == *id && s.essential)), "{name}: no essential is listed");
            assert!(listed.iter().all(|(id, ..)| *id != SETTINGS), "{name}: the settings have their own line");
            assert_eq!(listed.len(), specs.len() - essentials(specs).len() - 1, "{name}: every other panel is");
            assert!(p.floats.closed(SETTINGS), "{name}: the settings start closed");
        }
    }

    #[test]
    fn a_panel_closed_from_the_list_is_not_laid_out_and_comes_back() {
        let (t, d) = (Tokens::default(), DrawList::new(0.6));
        for (name, specs) in workspaces() {
            let mut p = Panels::new(specs);
            let shown = typical(name);
            for (id, _, open) in p.listed() {
                if id == crate::log::PANEL || id == HISTORY.id {
                    assert!(!open, "{name}: {id} starts closed");
                    continue;
                }
                if (matches!(name, "show" | "live") && OPTIONAL.contains(&id)) || (name == "module" && id == "drives") {
                    assert!(!open, "{name}: {id} is a running show's or Play's, it starts closed");
                    p.flip(id);
                }
                assert!(p.listed().iter().any(|(i, _, open)| *i == id && *open), "{name}: {id} open");
                p.flip(id);
                p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
                assert!(p.floats.view(id).is_none(), "{name}: {id} closed");
                assert!(p.listed().iter().any(|(i, _, open)| *i == id && !open));
                p.flip(id);
                p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
                assert_eq!(p.floats.view(id).is_some(), shown.iter().any(|(s, ..)| *s == id), "{name}: {id} back");
            }
            for s in specs.iter().filter(|s| s.essential) {
                p.flip(s.id);
                assert!(!p.floats.closed(s.id), "{name}: {} cannot close", s.id);
            }
        }
    }

    #[test]
    fn the_tools_pill_is_one_line_moves_by_its_handle_and_folds_to_its_wrench() {
        let (t, d) = (Tokens::default(), DrawList::new(0.6));
        let mut p = Panels::new(&BUILD);
        p.tools = Some((8.0 * t.size.row, t.size.row));
        let shown = typical("build");
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        let before = p.floats.view("tools").unwrap();
        assert!(before.whole.h < 2.0 * t.size.row, "one line: {before:?}");
        assert!(before.handle.y == before.whole.y && before.content.x >= before.handle.x + before.handle.w - 0.01, "the grip beside the tools");
        let (hx, hy) = (before.handle.x + before.handle.w * 0.5, before.handle.y + before.handle.h * 0.5);
        assert!(p.floats.press(hx, hy) && p.floats.dragging());
        p.floats.drag_to(hx, hy + 200.0);
        p.floats.release();
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        let moved = p.floats.view("tools").unwrap();
        assert!(moved.whole.y > before.whole.y + 10.0, "{before:?} → {moved:?}");
        let f = moved.fold;
        assert!(p.floats.press(f.x + f.w * 0.5, f.y + f.h * 0.5));
        p.floats.release();
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        let pill = p.floats.view("tools").unwrap();
        assert!(pill.collapsed && pill.whole.w == pill.whole.h, "folded: the wrench alone");
        assert!(p.floats.places()["tools"].collapsed, "kept folded");
        assert!(!p.floats.close("tools"), "essential in Build");
        assert!(p.floats.press(pill.whole.x + 2.0, pill.whole.y + 2.0));
        p.floats.release();
        assert!(!p.floats.collapsed("tools"), "a click on the wrench opens it");
    }

    #[test]
    fn builds_tools_start_at_the_stages_top_centre_until_moved_and_a_kept_place_wins() {
        let (t, d) = (Tokens::default(), DrawList::new(0.6));
        let shown = typical("build");
        let centre = |p: &Panels, size: (f32, f32)| {
            let (room, v) = (Panels::room(size, 52.0, t.size.gap), p.floats.view(TOOLS).unwrap().whole);
            (v.x + v.w * 0.5 - (room.x + room.w * 0.5), v.y - room.y)
        };
        let mut p = Panels::with_play(&BUILD, &BUILD_PLAY);
        p.tools = Some((8.0 * t.size.row, t.size.row));
        for size in [(1920.0, 1080.0), (1600.0, 900.0), (1280.0, 720.0), (1024.0, 640.0)] {
            p.layout(&d, &t, (size, 52.0), &[], &shown);
            let (dx, dy) = centre(&p, size);
            assert!(dx.abs() < 0.5 && dy.abs() < 0.01, "{size:?}: top centre, off by {dx},{dy}");
        }
        p.floats.toggle(TOOLS);
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        assert!(p.floats.view(TOOLS).unwrap().collapsed && centre(&p, (1600.0, 900.0)).0.abs() < 0.5, "the wrench at the centre");
        p.floats.toggle(TOOLS);
        assert!(p.show_mode(Some("scene")));
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        assert!(centre(&p, (1600.0, 900.0)).0.abs() < 0.5, "Play's preset starts from Edit's");
        p.show_mode(None);
        let mut all = Remembered::new();
        p.remember("build", &mut all);
        assert!(centred(&all["build"][TOOLS]), "kept as the default, not as the place it fell on");
        p.layout(&d, &t, ((1600.0, 900.0), 52.0), &[], &shown);
        let h = p.floats.view(TOOLS).unwrap().handle;
        assert!(p.floats.press(h.x + 2.0, h.y + 2.0));
        p.floats.drag_to(h.x + 2.0 - 300.0, h.y + 302.0);
        p.floats.release();
        let moved = p.floats.places()[TOOLS];
        assert!(!centred(&moved), "moved by the grip: the viewer's place");
        p.layout(&d, &t, ((1920.0, 1080.0), 52.0), &[], &shown);
        assert_eq!(p.floats.places()[TOOLS], moved, "a new window size leaves it where it was put");
        // a cache from before: Edit's Tools moved and folded, Play's elsewhere
        let edit = Place::at(BL, 120.0, 40.0).folded();
        let play = Place::at(TR, 200.0, 80.0);
        let mut old = Remembered::new();
        old.insert("build".into(), BTreeMap::from([(TOOLS.to_string(), edit)]));
        old.insert("build.play.asset".into(), BTreeMap::from([(TOOLS.to_string(), play)]));
        let mut q = Panels::with_play(&BUILD, &BUILD_PLAY);
        q.recall("build", &old);
        assert_eq!(q.floats.places()[TOOLS], edit);
        q.show_mode(Some("asset"));
        assert_eq!(q.floats.places()[TOOLS], play);
        q.show_mode(None);
        assert_eq!(q.floats.places()[TOOLS], edit);
        assert!(!q.floats.close(TOOLS) && !q.floats.closed(TOOLS), "essential: it only folds");
        for specs in [&SHOW[..], &MODULE[..]] {
            assert!(specs.iter().any(|s| s.id == TOOLS && !centred(&s.place)), "the other workspaces keep their places");
        }
    }

    fn apart(a: Rect, b: Rect) -> bool {
        a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y
    }

    /// Build with the gizmo and the Camera tools, laid out until it settles: the gizmo, the Camera tools and every other
    /// panel shown
    fn build_column(p: &mut Panels, t: &Tokens, d: &DrawList, size: (f32, f32)) -> (Rect, Rect, Vec<(&'static str, Rect)>) {
        let mut shown = typical("build");
        shown.push((DOP, crate::dop::WIDTH, Some(3.0 * t.size.row)));
        for _ in 0..3 {
            p.layout(d, t, (size, 52.0), &[], &shown);
        }
        let others = shown.iter().map(|s| s.0).chain([TOOLS]).filter(|id| *id != DOP).filter_map(|id| Some((id, p.floats.view(id)?.whole))).collect();
        (p.gizmo_at.expect("a place for the gizmo"), p.floats.view(DOP).expect("the Camera tools").whole, others)
    }

    fn build_with_gizmo(t: &Tokens) -> Panels {
        let mut p = Panels::with_play(&BUILD, &BUILD_PLAY);
        p.tools = Some((8.0 * t.size.row, t.size.row));
        p.gizmo = Some(GIZMO);
        p
    }

    #[test]
    fn the_gizmo_and_the_camera_tools_are_one_column_in_the_free_space_on_every_size() {
        let (t, d) = (Tokens::default(), DrawList::new(0.6));
        let gap = t.size.gap;
        // the defaults, then the Tools and a panel moved into the top right (too crowded for a column at 1100 px)
        for moved in [false, true] {
            for size in [(1100.0, 720.0), (1320.0, 800.0), (1920.0, 1080.0)].into_iter().filter(|s| !moved || s.0 > 1100.0) {
                let mut p = build_with_gizmo(&t);
                if moved {
                    p.floats.restore(&BTreeMap::from([(TOOLS.to_string(), Place::at(TR, 0.0, 0.0)), ("info".to_string(), Place::at(TR, 310.0, 0.0))]));
                }
                let (gizmo, dop, others) = build_column(&mut p, &t, &d, size);
                let room = Panels::room((size.0, size.1 - deck_kit::editor::status::reserve(&t)), 52.0, gap);
                assert!((dop.y - (gizmo.y + gizmo.h + gap)).abs() < 0.01, "{size:?} {moved}: a gap under the gizmo: {gizmo:?} {dop:?}");
                assert!((dop.x + dop.w - (gizmo.x + gizmo.w)).abs() < 0.01, "{size:?} {moved}: one column, right edges in line");
                assert!(gizmo.x >= room.x - 0.01 && gizmo.x + gizmo.w <= room.x + room.w + 0.01 && dop.y + dop.h <= room.y + room.h + 0.01, "{size:?} {moved}: inside the room");
                for (id, r) in &others {
                    assert!(apart(gizmo, *r) && apart(dop, *r), "{size:?} {moved}: the column clear of {id} {r:?}: {gizmo:?} {dop:?}");
                }
                assert!(centred(&p.floats.places()[DOP]), "{size:?} {moved}: still the default, not the place it fell on");
                if !moved {
                    // free from the top right: no column place further right on its row
                    assert!(others.iter().any(|(_, r)| r.x > gizmo.x && r.y < dop.y + dop.h + gap && gizmo.y < r.y + r.h + gap) || (gizmo.x + gizmo.w - room.x - room.w).abs() < 0.01, "{size:?}: as far right as it goes");
                }
            }
        }
    }

    #[test]
    fn a_stage_with_no_free_space_puts_the_column_in_the_top_right_corner_inside_the_room() {
        let (t, d) = (Tokens::default(), DrawList::new(0.6));
        for size in [(1100.0, 720.0), (1920.0, 1080.0)] {
            let mut p = build_with_gizmo(&t);
            // the Library resized over the whole stage: nowhere is free
            p.floats.restore(&BTreeMap::from([(crate::library::PANEL.to_string(), Place { size: Some((5000.0, 5000.0)), ..Place::at(BL, 0.0, 0.0) })]));
            let (gizmo, dop, _) = build_column(&mut p, &t, &d, size);
            let room = Panels::room((size.0, size.1 - deck_kit::editor::status::reserve(&t)), 52.0, t.size.gap);
            assert!((gizmo.x + gizmo.w - (room.x + room.w)).abs() < 0.01 && (gizmo.y - room.y).abs() < 0.01, "{size:?}: the top right corner: {gizmo:?} in {room:?}");
            assert!(gizmo.x >= room.x && gizmo.y + gizmo.h <= room.y + room.h, "{size:?}: inside the room");
            assert!((dop.y - (gizmo.y + gizmo.h + t.size.gap)).abs() < 0.01 && (dop.x + dop.w - (gizmo.x + gizmo.w)).abs() < 0.01, "{size:?}: the Camera tools still under it: {dop:?}");
            assert!(dop.x >= room.x - 0.01 && dop.y + dop.h <= room.y + room.h + 0.01, "{size:?}: inside the room");
        }
    }

    #[test]
    fn a_saved_camera_tools_place_wins_the_old_default_does_not_and_a_click_saves_nothing() {
        let (t, d) = (Tokens::default(), DrawList::new(0.6));
        let size = (1320.0, 800.0);
        // a place the viewer gave: kept, and the gizmo alone finds its place clear of it
        let saved = Place::at(BL, 120.0, 40.0);
        let mut p = build_with_gizmo(&t);
        p.recall("build", &BTreeMap::from([("build".to_string(), BTreeMap::from([(DOP.to_string(), saved)]))]));
        let (gizmo, dop, others) = build_column(&mut p, &t, &d, size);
        assert_eq!(p.floats.places()[DOP], saved, "a saved place is used as it is");
        assert!(dop.y > gizmo.y + gizmo.h + t.size.gap + 1.0 && apart(gizmo, dop), "not in the column: {gizmo:?} {dop:?}");
        assert!(others.iter().all(|(_, r)| apart(gizmo, *r)));
        // the old default (#1036's TopLeft 340,0) in a cache counts as never moved; its fold stays
        let mut q = build_with_gizmo(&t);
        q.recall("build", &BTreeMap::from([("build".to_string(), BTreeMap::from([(DOP.to_string(), OLD_DOP_DEFAULT)]))]));
        assert!(centred(&q.floats.places()[DOP]));
        let (gizmo, dop, _) = build_column(&mut q, &t, &d, size);
        assert!((dop.y - (gizmo.y + gizmo.h + t.size.gap)).abs() < 0.01, "back under the gizmo");
        let mut r = build_with_gizmo(&t);
        r.recall("build", &BTreeMap::from([("build".to_string(), BTreeMap::from([(DOP.to_string(), OLD_DOP_DEFAULT.folded())]))]));
        assert!(centred(&r.floats.places()[DOP]) && r.floats.collapsed(DOP));
        // a plain click on the head: no place saved; a drag: the viewer's place
        let h = q.floats.view(DOP).unwrap().handle;
        let (x, y) = (h.x + 4.0, h.y + h.h * 0.5);
        assert!(q.floats.press(x, y));
        q.floats.drag_to(x + 1.0, y);
        assert!(q.release());
        assert!(centred(&q.floats.places()[DOP]), "a click saves nothing: {:?}", q.floats.places()[DOP]);
        build_column(&mut q, &t, &d, size);
        assert!(q.floats.press(x, y));
        q.floats.drag_to(x - 200.0, y + 150.0);
        assert!(q.release());
        assert!(!centred(&q.floats.places()[DOP]), "moved by the head: kept");
    }

    #[test]
    fn play_shows_its_own_preset_and_stop_brings_edit_back() {
        let mut p = Panels::with_play(&BUILD, &BUILD_PLAY);
        p.floats.toggle("mixer");
        let edit = p.floats.places();
        assert!(p.show_mode(Some("scene")), "Play: the panels change");
        assert_eq!(p.play_kind(), Some("scene"));
        for id in BUILD_PLAY[0].closes {
            assert!(p.floats.closed(id), "{id} rests in Play");
        }
        assert!(!p.floats.closed("dop") && !p.floats.collapsed("mixer") && !p.floats.closed("info"), "what plays is out");
        assert_eq!(p.floats.places()["mixer"].corner, BL);
        assert_eq!(p.floats.places()["dop"].corner, TL);
        assert!(!p.show_mode(Some("scene")), "already Play: nothing changes");
        p.floats.reopen("tree");
        assert!(p.show_mode(None), "Stop");
        assert_eq!(p.floats.places(), edit, "Edit's layout as it was");
        assert!(p.show_mode(Some("scene")));
        assert!(!p.floats.closed("tree"), "the viewer's own Play is remembered for scenes");
        p.show_mode(None);
        p.show_mode(Some("asset"));
        assert!(p.floats.closed("tree"), "an asset tab has a Play of its own");
        assert!(p.floats.closed("dop") && !p.floats.closed("mixer"), "no camera to work in an asset");
        p.show_mode(None);
        assert_eq!(p.floats.places(), edit);
    }

    #[test]
    fn a_module_plays_with_its_drives_out() {
        let mut p = Panels::with_play(&MODULE, &MODULE_PLAY);
        assert!(p.floats.closed("drives"), "Edit: nothing drives yet");
        p.show_mode(Some("module"));
        assert!(!p.floats.closed("drives") && p.floats.closed(crate::library::PANEL));
        p.show_mode(None);
        assert!(p.floats.closed("drives") && !p.floats.closed(crate::library::PANEL));
        for (specs, sets) in [(&BUILD[..], &BUILD_PLAY[..]), (&MODULE[..], &MODULE_PLAY[..])] {
            for s in sets {
                for id in s.closes.iter().chain(s.opens.iter().map(|(id, _)| id)) {
                    assert!(specs.iter().any(|x| x.id == *id && !x.essential), "{}: {id} is a panel of its workspace that closes", s.kind);
                }
            }
        }
        let mut home = Panels::new(&HOME);
        assert!(!home.show_mode(Some("x")) && home.play_kind().is_none(), "a workspace without Play stays");
        assert!(!p.show_mode(Some("scene")) && p.play_kind().is_none(), "a kind without Play is Edit");
    }

    #[test]
    fn home_has_a_library_closed_until_open_or_search_opens_it() {
        // Home and a workspace opened empty (drawn as Home) show ☰ Open …'s and Search's Library (#1189)
        let mut home = Panels::new(&HOME);
        assert!(home.floats.closed(crate::library::PANEL), "Home starts quiet");
        home.floats.reopen(crate::library::PANEL);
        assert!(!home.floats.closed(crate::library::PANEL));
        assert!(HOME.iter().all(|s| !s.essential), "every Home panel closes");
    }

    #[test]
    fn edit_and_play_places_are_kept_apart_in_the_cache() {
        let mut p = Panels::with_play(&BUILD, &BUILD_PLAY);
        p.show_mode(Some("asset"));
        p.floats.reopen(crate::library::PANEL);
        p.show_mode(None);
        p.show_mode(Some("scene"));
        p.floats.toggle("mixer");
        let mut all = Remembered::new();
        p.remember("build", &mut all);
        assert!(!all["build"]["tree"].closed, "Edit's places, also while Play shows");
        assert!(all["build.play.scene"]["mixer"].collapsed && all["build.play.scene"]["tree"].closed);
        assert!(!all["build.play.asset"][crate::library::PANEL].closed);
        let mut q = Panels::with_play(&BUILD, &BUILD_PLAY);
        q.recall("build", &all);
        assert!(!q.floats.closed("tree"), "Edit shows at the start");
        q.show_mode(Some("scene"));
        assert!(q.floats.collapsed("mixer"), "Play as the viewer left it");
        q.show_mode(Some("asset"));
        assert!(!q.floats.closed(crate::library::PANEL));
    }

    #[test]
    fn long_preset_reports_measure_scroll_and_leave_later_controls_reachable() {
        use crate::inspector::{self, Field, PresetLine};
        use deck_space::rig::{ApplyEntry, ApplyReason};
        let t = Tokens::default();
        let mut panels = Panels::new(&BUILD);
        let line = PresetLine { shown: true, rows: (0..80).map(|i| ApplyEntry {
            track: Some("voice".into()), path: format!("absent{i}.gain"), requested: 7.0,
            reason: ApplyReason::Missing, used: None, bounds: None,
        }).collect(), ..Default::default() };
        let shown = [("inspector", t.size.inspector, None)];
        let mut bottom_visible = false;
        for frame in 0..3 {
            let mut d = DrawList::new(0.6);
            panels.layout(&d, &t, ((1024.0, 640.0), 52.0), &[], &shown);
            let o = panels.open(&mut d, &t, "inspector", (-1.0, -1.0), 0).unwrap();
            let mut y = o.area.y;
            let mut hits = inspector::presets(&mut d, &t, o.area, &mut y, &line);
            let r = Rect { x: o.area.x, y, w: o.area.w, h: t.size.row };
            deck_kit::editor::controls::field(&mut d, &t, r, "later knob", ("field", "rest"), true);
            hits.push((r, Field::Knob(0)));
            panels.close(&mut d, o, &mut hits);
            if frame == 0 {
                assert!(panels.measured["inspector"] > 640.0);
                assert!(!hits.iter().any(|(_, f)| *f == Field::Knob(0)), "offscreen controls have no hit");
            }
            if frame == 1 {
                let v = panels.floats.view("inspector").unwrap();
                assert!(v.over > 0.0);
                assert!(panels.floats.wheel(v.content.x + 2.0, v.content.y + 2.0, -100000.0));
            }
            if frame == 2 {
                bottom_visible = hits.iter().any(|(_, f)| *f == Field::Knob(0));
                let v = panels.floats.view("inspector").unwrap();
                assert!(d.prims().iter().any(|p| matches!(p,
                    deck_kit::base::draw::Prim::Text { y, start, end, .. }
                    if d.text_of(*start, *end).contains("absent79") && *y >= v.content.y && *y < v.content.y + v.content.h
                )), "the last report scrolls into view too");
            }
        }
        assert!(bottom_visible);
    }

    #[test]
    fn places_come_back_from_the_cache_file() {
        let file = std::env::temp_dir().join(format!("deck-editor-panels-{}.json", std::process::id()));
        let mut all = Remembered::new();
        let mut p = Panels::new(&SHOW);
        p.floats.toggle("rows");
        p.flip("library");
        all.insert("show".into(), p.floats.places());
        save(&file, &all);
        let back = load(&file);
        std::fs::remove_file(&file).ok();
        assert_eq!(back, all);
        let mut q = Panels::new(&SHOW);
        q.floats.restore(&back["show"]);
        assert!(q.floats.collapsed("rows"));
        assert!(q.floats.closed("library"));
        assert!(load(Path::new("no/such/file.json")).is_empty(), "nothing kept: the defaults");
    }
}
