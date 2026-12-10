//! The ☰ menu (the creator's main menu, picture A2's deck side): a popover under the bar's ☰ at the right. Views (with
//! the four states of every view of the workspace in front, only here – RULES H16) and Save workspace · Search; Open ·
//! New … · Settings · Audio & inputs · Account ↗ · Quit to stage · Docs ↗; at its foot the load and the build.
use crate::bar::Action;
use crate::home;
use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::editor::controls;
use deck_ui::stage::{ViewState, VIEW_STATES};
use std::time::Instant;

/// a line of the menu
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Line {
    Views,
    SaveWorkspace,
    Search,
    Do(Action),
    Docs,
}

/// the menu top down; `None` = a divider
pub const LINES: [Option<(Line, &str, &str)>; 11] = [
    Some((Line::Views, "Views", "sidebar")),
    Some((Line::SaveWorkspace, "Save workspace", "layers")),
    Some((Line::Search, "Search", "search")),
    None,
    Some((Line::Do(Action::Open), "Open …", "folder")),
    Some((Line::Do(Action::New), "New …", "plus")),
    Some((Line::Do(Action::Settings), "Settings", "settings")),
    Some((Line::Do(Action::Audio), "Audio & inputs", "activity")),
    Some((Line::Do(Action::Account), "Account", "account")),
    Some((Line::Do(Action::Quit), "Quit to stage", "monitor")),
    Some((Line::Docs, "Docs", "book")),
];

/// what a line says at its right: a key, or that it leaves for the browser
fn trail(l: Line) -> &'static str {
    match l {
        Line::Do(Action::Quit) => "F9",
        Line::Do(Action::Open) => "Ctrl O",
        _ => "",
    }
}

/// what hovering a line that can be done says (#1029: Open … is the Library, the one place to open anything)
pub fn help(a: Action) -> &'static str {
    match a {
        Action::Open => "Click to open the Library: everything opens from there.",
        _ => "Click to do it.",
    }
}

/// Ctrl O (⌘ O): the menu's Open …
pub fn is_open_key(key: &winit::keyboard::Key, ctrl: bool) -> bool {
    ctrl && matches!(key, winit::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("o"))
}

/// what New … makes: a scene and a show open as dialogs on the overlay level
pub const NEW: [(home::New, &str); 4] = [(home::New::Scene, "Scene"), (home::New::EmptyScene, "Empty scene"), (home::New::Show, "Show"), (home::New::Module, "Module")];

/// a press on the menu
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    Line(Line),
    New(home::New),
    View(&'static str, ViewState),
    Panel(Side),
    /// the menu's ground: nothing, the menu stays
    Ground,
}

/// the part open beside the menu
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Views,
    New,
}

impl Side {
    pub fn trigger(self) -> Press {
        Press::Line(match self { Self::Views => Line::Views, Self::New => Line::Do(Action::New) })
    }
}

impl Press {
    pub fn trigger(self) -> Option<Side> {
        match self {
            Self::Line(Line::Views) => Some(Side::Views),
            Self::Line(Line::Do(Action::New)) => Some(Side::New),
            _ => None,
        }
    }

    fn panel(self) -> Option<Side> {
        match self {
            Self::View(..) => Some(Side::Views),
            Self::New(_) => Some(Side::New),
            Self::Panel(id) => Some(id),
            _ => None,
        }
    }
}

#[derive(Default)]
pub struct State {
    pub child: controls::TimedChild<Side>,
    pub focus: Option<Press>,
    direct: Option<Side>,
}

impl State {
    pub fn hit(&self, hits: &[(Rect, Press)], (x, y): (f32, f32)) -> Option<Press> {
        hits.iter().find(|(r, p)| r.has(x, y) && p.panel().is_none_or(|id| Some(id) == self.child.active())).map(|(_, p)| *p)
    }

    pub fn pointer(&mut self, hit: Option<Press>, enabled: bool, now: Instant, motion: bool) {
        use controls::ChildHit;
        self.focus = hit.filter(|p| matches!(p, Press::New(_) | Press::View(..)));
        let region = match hit {
            Some(p @ Press::Line(_)) => p.trigger().filter(|_| enabled).map_or(ChildHit::Sibling, ChildHit::Trigger),
            Some(Press::View(..) | Press::New(_) | Press::Panel(_)) => ChildHit::Panel,
            _ => ChildHit::Outside,
        };
        self.child.pointer(region, now, motion);
    }

    pub fn open(&mut self, id: Side, now: Instant, motion: bool) {
        self.child.set(Some(id), now, motion);
        self.direct = Some(id);
    }

    pub fn click(&mut self, id: Side, now: Instant, motion: bool) {
        if self.child.active() == Some(id) && self.direct == Some(id) {
            self.back(now, motion);
        } else {
            self.open(id, now, motion);
        }
        self.focus = None;
    }

    pub fn back(&mut self, now: Instant, motion: bool) {
        self.focus = self.child.active().map(Side::trigger);
        self.child.set(None, now, motion);
        self.direct = None;
    }

    pub fn tick(&mut self, now: Instant, motion: bool) {
        let before = self.child.active();
        self.child.tick(now, motion);
        if self.child.active() != before || self.direct != self.child.active() {
            self.direct = None;
        }
    }

    pub fn step(&mut self, items: &[Press], down: bool) {
        self.child.cancel_wait();
        if items.is_empty() {
            self.focus = None;
            return;
        }
        let index = items.iter().position(|p| Some(*p) == self.focus);
        let last = items.len() - 1;
        self.focus = Some(items[match (down, index) {
            (true, Some(i)) => (i + 1) % items.len(),
            (false, Some(i)) => (i + last) % items.len(),
            (true, None) => 0,
            (false, None) => last,
        }]);
    }
}

impl crate::App {
    /// Open …: the Library panel of the workspace in front, as Search opens it but not typing (#1029; the rig picker it
    /// was stays the Inspector's)
    pub(crate) fn open_library(&mut self) {
        // the switcher over an open item steps aside for it; Home and a workspace opened empty show Home's Library (#1189)
        if self.tabs.front.is_some() {
            self.switcher = false;
        }
        self.panels_mut().floats.reopen(crate::library::PANEL);
        self.panels_moved = true;
        if self.args.frames.is_some() {
            tracing::info!(target: "deck_editor::main_menu", library_open = !self.panels().floats.closed(crate::library::PANEL), rig_picker = self.menu.is_some(), home = self.switcher_shows(), empty = ?self.empty_ws, "open");
        }
    }

    /// Ctrl O pressed: Open …, unless a field is typing or the menu line is off here
    pub(crate) fn open_key(&mut self, key: &winit::keyboard::Key) -> bool {
        let ctrl = self.mods.control_key() || self.mods.super_key();
        if !is_open_key(key, ctrl) || self.panel.field.focused || self.show.typing.is_some() || self.menu_why_not(Action::Open).is_some() {
            return false;
        }
        self.main_menu = None;
        self.open_library();
        true
    }

    pub(crate) fn open_main_menu(&mut self, side: Option<Side>) {
        let mut menu = State::default();
        if let Some(side) = side {
            menu.open(side, Instant::now(), self.settings.motion.allows(self.settings.motion.panel_transitions));
        }
        self.menu_hits.clear();
        self.main_menu = Some(menu);
    }

    pub(crate) fn menu_line_enabled(&self, line: Line) -> bool {
        match line {
            Line::Views => self.deck_ws().is_some(),
            Line::Do(a) => self.menu_why_not(a).is_none(),
            _ => true,
        }
    }

    pub(crate) fn main_menu_pointer(&mut self, cursor: (f32, f32)) {
        let hit = self.main_menu.as_ref().and_then(|m| m.hit(&self.menu_hits, cursor));
        if self.args.frames.is_some() {
            tracing::trace!(?cursor, ?hit, "pointer");
        }
        let enabled = match hit { Some(Press::Line(l)) => self.menu_line_enabled(l), _ => true };
        if let Some(menu) = &mut self.main_menu {
            menu.pointer(hit, enabled, Instant::now(), self.settings.motion.allows(self.settings.motion.panel_transitions));
        }
    }

    fn menu_items(&self, level: Option<Side>) -> Vec<Press> {
        match level {
            None => LINES.iter().flatten().filter(|l| self.menu_line_enabled(l.0)).map(|l| Press::Line(l.0)).collect(),
            Some(Side::New) => NEW.iter().map(|(n, _)| Press::New(*n)).collect(),
            Some(Side::Views) => self.menu_views().iter().flat_map(|v| deck_ui::stage::VIEW_STATES.map(|s| Press::View(v.0, s))).collect(),
        }
    }

    pub(crate) fn main_menu_key(&mut self, key: &winit::keyboard::Key) -> bool {
        use winit::keyboard::{Key, NamedKey::*};
        let Key::Named(key @ (ArrowDown | ArrowUp | ArrowLeft | ArrowRight | Enter | Space | Escape)) = key else { return false };
        let active = self.main_menu.as_ref().and_then(|menu| menu.child.active());
        let items = self.menu_items(active);
        let Some(menu) = &mut self.main_menu else { return false };
        let focus = menu.focus;
        if self.args.frames.is_some() {
            tracing::trace!(?key, ?active, ?focus, "key");
        }
        let motion = self.settings.motion.allows(self.settings.motion.panel_transitions);
        let now = Instant::now();
        menu.child.cancel_wait();
        match key {
            Escape if active.is_none() => self.main_menu = None,
            Escape | ArrowLeft if active.is_some() => menu.back(now, motion),
            ArrowDown | ArrowUp => menu.step(&items, *key == ArrowDown),
            ArrowRight | Enter | Space => {
                if let Some(item) = focus.filter(|p| items.contains(p)).or_else(|| items.first().copied()) {
                    if let Some(side) = item.trigger() {
                        menu.open(side, now, motion);
                        let children = self.menu_items(Some(side));
                        if let Some(menu) = &mut self.main_menu {
                            menu.step(&children, true);
                        }
                    } else if *key != ArrowRight {
                        self.main_menu_press(Some(item));
                    }
                }
            }
            _ => {}
        }
        true
    }
}

/// what the menu shows
pub struct Menu<'a> {
    /// whether each line can be done now (a line missing: it can)
    pub disabled: &'a [Line],
    pub active: Option<Side>,
    pub child: Option<controls::ChildFrame<Side>>,
    pub focus: Option<Press>,
    /// the views of the workspace in front: id, name, icon, state
    pub views: &'a [(&'static str, &'static str, &'static str, ViewState)],
    /// the foot: the load, the build
    pub load: &'a str,
    pub build: &'a str,
}

/// the menu under `at` (the ☰'s place), its right edge on the ☰'s; what each place does
pub fn draw(d: &mut DrawList, t: &Tokens, at: Rect, m: &Menu, pointer: (f32, f32)) -> Vec<(Rect, Press)> {
    let (row, pad, px) = (t.size.row, t.size.pad, t.size.font);
    let w = t.size.rem(17.5);
    let lines = &LINES;
    let dividers = lines.iter().filter(|l| l.is_none()).count() as f32 + 1.0;
    let foot = t.size.small * 1.5 * 2.0 + pad;
    let h = pad + lines.iter().filter(|l| l.is_some()).count() as f32 * row + dividers * pad * 1.4 + foot + pad;
    let r = Rect { x: (at.x + at.w - w).max(0.0), y: at.y + at.h + t.size.rem(0.43), w, h };
    let mut out = Vec::new();
    let halo = controls::popover(d, t, r, t.size.radius * 2.0);
    let mut y = r.y + pad * 0.5;
    for l in lines {
        let Some((line, word, icon)) = *l else {
            d.line((r.x, y + pad * 0.7), (r.x + r.w, y + pad * 0.7), 0.5, t.color.line);
            y += pad * 1.4;
            continue;
        };
        let place = Rect { x: r.x + pad * 0.5, y, w: r.w - pad, h: row };
        let enabled = !m.disabled.contains(&line);
        let open = m.active.is_some_and(|side| side.trigger() == Press::Line(line));
        let state = if !enabled { "disabled" } else if open || place.has(pointer.0, pointer.1) { "hover" } else { "rest" };
        let s = t.kit("menu_item", state);
        if let Some(g) = s.ground.filter(|_| state == "hover") {
            d.round_rect(place.x, place.y, place.w, place.h, row * 0.5, g);
        }
        let ink = s.text.unwrap_or(if enabled { t.color.text } else { t.color.muted });
        let isz = t.size.rem(1.0);
        d.icon(place.x + pad, y + (row - isz) * 0.5, isz, icon, if enabled { t.color.muted } else { ink });
        let tx = place.x + pad * 2.0 + isz;
        let used = d.sans(tx, y + (row - px * 1.25) * 0.5, px, word, ink);
        let external = matches!(line, Line::Do(Action::Account) | Line::Docs);
        if external {
            let s = px * 0.75;
            controls::arrow_out(d, (tx + used + pad * 0.5, y + (row - s) * 0.5 - s * 0.2), s, ink);
        }
        let right = place.x + place.w - pad;
        let k = trail(line);
        if !k.is_empty() {
            let kw = d.sans_width(t.size.small, k);
            d.sans(right - kw, y + (row - t.size.small * 1.25) * 0.5, t.size.small, k, t.color.muted);
        }
        if matches!(line, Line::Views | Line::Do(Action::New)) {
            let s = t.size.rem(0.8);
            d.icon(right - s, y + (row - s) * 0.5, s, if open { "previous" } else { "next" }, t.color.muted);
        }
        if m.focus == Some(Press::Line(line)) {
            controls::focus_ring(d, t, place, row * 0.5);
        }
        out.push((place, Press::Line(line)));
        y += row;
    }
    // the foot: the load and the build, as the bar had them
    d.line((r.x, y + pad * 0.5), (r.x + r.w, y + pad * 0.5), 0.5, t.color.line);
    y += pad;
    let small = t.size.small;
    d.text(r.x + pad * 1.5, y + small * 0.25, small, &controls::fit(m.load, ((r.w - 3.0 * pad) / d.advance(small)) as usize), t.color.muted);
    d.text(r.x + pad * 1.5, y + small * 1.75, small, m.build, t.color.muted);
    d.restore_halo(halo);
    out.push((r, Press::Ground));
    let Some(child) = m.child else { return out };
    let from = d.prims().len();
    let anchor = Rect { y: r.y + child.offset_y, ..r };
    let beside = match child.id {
        Side::Views => views(d, t, anchor, m.views, pointer),
        Side::New => new(d, t, anchor, pointer),
    };
    if let Some((r, _)) = beside.iter().find(|(_, p)| Some(*p) == m.focus) {
        controls::focus_ring(d, t, *r, t.size.radius);
    }
    if child.opacity < 1.0 {
        d.fade_from(from, child.opacity);
    }
    if m.active == Some(child.id) { beside.into_iter().chain(out).collect() } else { out }
}

/// the views of the workspace in front beside the menu, at its left: each with its four states, the one it is in lit
fn views(d: &mut DrawList, t: &Tokens, menu: Rect, views: &[(&'static str, &'static str, &'static str, ViewState)], pointer: (f32, f32)) -> Vec<(Rect, Press)> {
    let (row, pad, px) = (t.size.row, t.size.pad, t.size.font);
    let w = t.size.rem(21.0);
    let head = t.size.label * 2.4;
    let h = pad + head + views.len().max(1) as f32 * row + pad;
    let r = Rect { x: (menu.x - w - t.size.rem(0.29)).max(0.0), y: menu.y, w, h };
    let halo = controls::popover(d, t, r, t.size.radius * 2.0);
    controls::label(d, t, r.x + pad * 1.5, r.y + pad + t.size.label * 0.3, "Every view", t.color.muted);
    let mut out = Vec::new();
    let b = row - t.size.rem(0.4);
    let states_w = VIEW_STATES.len() as f32 * (b + 2.0);
    let mut y = r.y + pad + head;
    for &(id, name, icon, state) in views {
        let isz = t.size.rem(1.0);
        d.icon(r.x + pad * 1.5, y + (row - isz) * 0.5, isz, icon, t.color.muted);
        let tx = r.x + pad * 2.5 + isz;
        let room = r.x + r.w - pad - states_w - tx - pad;
        d.sans(tx, y + (row - px * 1.25) * 0.5, px, &controls::fit_sans(d, px, name, room.max(px)), t.color.text);
        let mut bx = r.x + r.w - pad - states_w;
        for s in VIEW_STATES {
            let place = Rect { x: bx, y: y + (row - b) * 0.5, w: b, h: b };
            let kit = if s == state { "on" } else if place.has(pointer.0, pointer.1) { "hover" } else { "rest" };
            controls::icon_button_in(d, t, place, s.icon(), kit);
            out.push((place, Press::View(id, s)));
            bx += b + 2.0;
        }
        y += row;
    }
    d.restore_halo(halo);
    out.push((r, Press::Panel(Side::Views)));
    out
}

/// New …'s three beside the menu, level with its line
fn new(d: &mut DrawList, t: &Tokens, menu: Rect, pointer: (f32, f32)) -> Vec<(Rect, Press)> {
    let (row, pad) = (t.size.row, t.size.pad);
    let w = t.size.rem(11.0);
    let at_line = LINES.iter().position(|l| matches!(l, Some((Line::Do(Action::New), ..)))).unwrap_or(0);
    let dividers = LINES[..at_line].iter().filter(|l| l.is_none()).count() as f32;
    let y = menu.y + pad * 0.5 + (at_line as f32 - dividers) * row + dividers * pad * 1.4 - pad * 0.5;
    let names: Vec<controls::Action> = NEW.iter().map(|(_, n)| controls::Action { label: n, enabled: true, external: false }).collect();
    let x = (menu.x - w - t.size.rem(0.29)).max(0.0);
    let places = controls::actions(d, t, (x, y), w, &names, pointer);
    let panel = Rect { x, y, w, h: pad + row * NEW.len() as f32 };
    places.into_iter().zip(NEW).map(|(r, (what, _))| (r, Press::New(what))).chain([(panel, Press::Panel(Side::New))]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menu<'a>(active: Option<Side>, views: &'a [(&'static str, &'static str, &'static str, ViewState)]) -> Menu<'a> {
        Menu { disabled: &[Line::Do(Action::Quit)], active, child: active.map(|id| controls::ChildFrame { id, opacity: 1.0, offset_y: 0.0 }), focus: None, views, load: "CPU 7 % · 48 kHz · GPU 3 % · 60 fps", build: "0.1.0.r4781" }
    }

    const ME: Rect = Rect { x: 1550.0, y: 8.0, w: 36.0, h: 36.0 };

    #[test]
    fn open_is_the_library_with_ctrl_o_and_says_so() {
        use winit::keyboard::{Key, NamedKey};
        assert_eq!(trail(Line::Do(Action::Open)), "Ctrl O");
        assert!(help(Action::Open).contains("Library"));
        assert_eq!(help(Action::Settings), "Click to do it.");
        assert!(is_open_key(&Key::Character("o".into()), true) && is_open_key(&Key::Character("O".into()), true));
        assert!(!is_open_key(&Key::Character("o".into()), false));
        assert!(!is_open_key(&Key::Character("s".into()), true) && !is_open_key(&Key::Named(NamedKey::Enter), true));
    }

    #[test]
    fn pointer_rest_gap_and_exit_keep_their_deadlines_with_either_motion_setting() {
        use std::time::Duration;
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        for motion in [false, true] {
            let mut menu = State::default();
            let views = Some(Side::Views.trigger());
            menu.pointer(views, true, at(0), motion);
            menu.pointer(None, true, at(90), motion);
            menu.tick(at(160), motion);
            assert_eq!(menu.child.active(), None);
            menu.pointer(views, true, at(200), motion);
            menu.pointer(views, true, at(230), motion);
            menu.tick(at(379), motion);
            assert_eq!(menu.child.active(), None);
            menu.tick(at(380), motion);
            let frame = menu.child.frame(at(440), motion).unwrap();
            assert_eq!((frame.opacity, frame.offset_y), if motion { (0.5, 2.0) } else { (1.0, 0.0) });
            menu.pointer(None, true, at(501), motion);
            menu.pointer(Some(Press::Panel(Side::Views)), true, at(740), motion);
            menu.tick(at(800), motion);
            assert_eq!(menu.child.active(), Some(Side::Views));
            menu.pointer(None, true, at(810), motion);
            menu.pointer(None, true, at(980), motion);
            menu.tick(at(1059), motion);
            assert_eq!(menu.child.active(), Some(Side::Views));
            menu.tick(at(1060), motion);
            assert_eq!(menu.child.active(), None);
            assert_eq!(menu.child.frame(at(1100), motion).map(|f| f.opacity), motion.then_some(0.5));
            assert!(menu.child.frame(at(1140), motion).is_none());
        }
    }

    #[test]
    fn sibling_disabled_and_direct_input_cancel_pending_hover_and_retired_hits() {
        let now = Instant::now();
        let later = now + std::time::Duration::from_secs(1);
        let mut menu = State::default();
        let views = Some(Side::Views.trigger());
        for (next, enabled) in [(Some(Press::Line(Line::Search)), true), (views, false)] {
            menu.pointer(views, true, now, true);
            menu.pointer(next, enabled, now, true);
            menu.tick(later, true);
            assert_eq!(menu.child.active(), None);
        }
        menu.pointer(views, true, now, true);
        menu.click(Side::New, now, true);
        menu.tick(later, true);
        assert_eq!(menu.child.active(), Some(Side::New));
        let hits = [(ME, Press::New(home::New::Scene))];
        assert_eq!(menu.hit(&hits, (ME.x, ME.y)), Some(hits[0].1));
        menu.back(later, true);
        assert_eq!(menu.focus, Some(Side::New.trigger()));
        assert_eq!(menu.hit(&hits, (ME.x, ME.y)), None);
        let mut model = self::menu(None, &[]);
        model.child = menu.child.frame(later, true);
        let mut d = DrawList::new(0.6);
        let hits = draw(&mut d, &Tokens::default(), ME, &model, (0.0, 0.0));
        assert!(d.texts().contains(&"Scene"));
        assert!(hits.iter().all(|(_, p)| p.panel().is_none()));
    }

    #[test]
    fn the_menu_has_views_and_its_lines_then_the_load_and_the_build() {
        let t = Tokens::default();
        let mut d = DrawList::new(0.6);
        let places = draw(&mut d, &t, ME, &menu(None, &[]), (0.0, 0.0));
        let texts = d.texts();
        for want in ["Views", "Save workspace", "Search", "Open …", "New …", "Settings", "Audio & inputs", "Account", "Quit to stage", "F9", "Docs", "0.1.0.r4781"] {
            assert!(texts.contains(&want), "{want}: {texts:?}");
        }
        assert!(texts.iter().any(|s| s.contains("48 kHz")));
        assert!(!texts.iter().any(|s| s.contains("Publish")), "Publish is the bar's");
        let lines: Vec<Line> = places.iter().filter_map(|(_, p)| if let Press::Line(l) = p { Some(*l) } else { None }).collect();
        assert_eq!(lines.len(), 10);
        let ground = places.iter().find(|(_, p)| *p == Press::Ground).unwrap().0;
        assert!((ground.x + ground.w - (ME.x + ME.w)).abs() < 0.01 && ground.y > ME.y + ME.h, "under the ☰, its right edge on it");
    }

    #[test]
    fn views_open_beside_it_with_four_states_each_the_one_on_lit() {
        let t = Tokens::default();
        let mut d = DrawList::new(0.6);
        let views = [("rows", "Rows", "list", ViewState::Panel), ("cues", "Cues", "list", ViewState::Hidden)];
        let places = draw(&mut d, &t, ME, &menu(Some(Side::Views), &views), (0.0, 0.0));
        let states: Vec<Press> = places.iter().map(|(_, p)| *p).filter(|p| matches!(p, Press::View(..))).collect();
        assert_eq!(states.len(), 8);
        assert!(states.contains(&Press::View("cues", ViewState::Full)));
        assert!(d.texts().contains(&"EVERY VIEW") && d.texts().contains(&"Cues"));
        let first_view = places.iter().find(|(_, p)| matches!(p, Press::View(..))).unwrap().0;
        assert!(first_view.x < ME.x - t.size.rem(17.5), "at the menu's left");
    }

    #[test]
    fn new_offers_a_scene_an_empty_scene_a_show_and_a_module() {
        let t = Tokens::default();
        let mut d = DrawList::new(0.6);
        let places = draw(&mut d, &t, ME, &menu(Some(Side::New), &[]), (0.0, 0.0));
        let made: Vec<Press> = places.iter().map(|(_, p)| *p).filter(|p| matches!(p, Press::New(_))).collect();
        assert_eq!(made, [Press::New(home::New::Scene), Press::New(home::New::EmptyScene), Press::New(home::New::Show), Press::New(home::New::Module)]);
    }

    #[test]
    fn moving_child_paints_and_hits_the_same_rows_without_moving_the_parent() {
        let t = Tokens::default();
        let mut model = menu(Some(Side::New), &[]);
        let mut d = DrawList::new(0.6);
        let rest = draw(&mut d, &t, ME, &model, (0.0, 0.0));
        model.child = Some(controls::ChildFrame { id: Side::New, opacity: 0.0, offset_y: 4.0 });
        d.clear();
        let rising = draw(&mut d, &t, ME, &model, (0.0, 0.0));
        for ((r, p), (moved, press)) in rest.iter().zip(rising) {
            assert_eq!(*p, press);
            assert_eq!(moved.y, r.y + if p.panel().is_some() { 4.0 } else { 0.0 });
        }
        use deck_kit::base::draw::Prim;
        let inks: Vec<_> = d.prims().iter().filter_map(|p| match p {
            Prim::Text { color, halo, .. } => Some((color[3], halo[3])), _ => None
        }).collect();
        assert_eq!(&inks[inks.len() - NEW.len()..], &[(0.0, 0.0); 4]);
    }
}
