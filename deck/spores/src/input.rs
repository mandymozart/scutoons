//! What a person does to the widget, for every platform (winit natively, the DOM in the browser): the wheel zooms round
//! the pointer and a touchpad's two fingers pan, a grab (the middle button, or the left with space held) pans, a press on
//! the canvas starts a box, Tab (shift: back) moves the focus, Escape lets the selection go, F frames the selection (or
//! everything), ctrl+G groups it; the right click, a spore's … and the menu key open its menu (menu.rs). What only the host
//! can do to its documents comes back as a `Gesture`.
use crate::state::{At, ControlDrag};
use crate::{Hit, State};
use deck_kit::base::graph::{self, PILL};
use deck_kit::editor::controls::Rect;
use protocol::spore_network::{Control, Direction, Signal, Weave};

/// a key the widget takes
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Tab,
    Enter,
    Escape,
    /// F: frame
    Frame,
    /// ctrl+G: group the selection
    Group,
    /// the menu key (or shift+F10): the focused spore's menu
    Menu,
    /// Alt ←: back to the level gone from
    Back,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// a notch or a pinch zooms round `at`, a touchpad's two fingers pan
    Wheel { at: (f32, f32), delta: (f32, f32), fingers: bool, pinch: bool },
    /// a press that pans, at
    Grab { at: (f32, f32) },
    /// the pointer moved with a button down
    Drag { at: (f32, f32) },
    /// the button let go
    Release,
    /// space or shift held (true) or let go
    Space(bool),
    Shift(bool),
    /// a key, the pointer at
    Key { key: Key, at: (f32, f32) },
    /// a press on what the last paint returned, the pointer at
    Press { hit: Hit, at: (f32, f32) },
    DoublePress { hit: Hit },
    /// the right click on what the last paint returned, the pointer at
    Context { hit: Hit, at: (f32, f32) },
}

/// what the host does to its documents (the widget changed nothing for it)
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    OpenEditor(String),
    /// Open a level on the breadcrumb path.
    Level(String),
    /// Open a spore's inside.
    Enter(String),
    /// Follow the address carried by a border row.
    Follow(String),
    Set { spore: String, item: String, value: f64 },
    /// a spore's held text pressed (Frame's or Render's look): the host offers what it may become
    Text { spore: String, item: String },
    Fire { spore: String, item: String },
    /// fold or open a spore, or a group's pill (`group:<id>`)
    Fold(String),
    /// group these spores
    Group(Vec<String>),
    /// a note beside this spore (none: after the weave), to be typed
    Note(Option<String>),
    /// a group's label to be typed, its colour to change, it to fold – by its index in the canvas
    RenameGroup(usize),
    RecolourGroup(usize),
    FoldGroup(usize),
    /// a note to be typed, by its index in the canvas
    EditNote(usize),
    /// a port pressed: a thread starts or lifts there
    TakePin(At),
    /// a spore pressed at `from`: the host may carry it
    TakeSpore { id: String, from: (f32, f32) },
    /// a spore's menu to open at `at` (its lines: menu.rs `lines`; a chosen one: `State::run`)
    Menu { spore: String, at: (f32, f32) },
    /// a spore's inside to fetch (the level at `address`) and hand back to `State::unfold`
    Unfold { spore: String, address: String },
    /// a change asked of this spore of an unfolded inside, refused (menu.rs `refused_text` says why)
    Refused(String),
}

impl State {
    /// One event. True when the widget took it; the gesture the host carries out, if any.
    pub fn handle(&mut self, e: Event) -> (bool, Option<Gesture>) {
        self.handle_weave(e, None)
    }

    /// One event on `weave`; a change asked of an unfolded inside comes back refused (`State::screen`).
    pub fn handle_weave(&mut self, e: Event, weave: Option<&Weave>) -> (bool, Option<Gesture>) {
        let (took, g) = self.handle_inner(e, weave);
        // An unfolded group whose inside the canvas's own home stores draws the same event outlet as its own level.
        // Leave insides stored elsewhere under the normal screen.
        if let Some(Gesture::Fire { spore, item }) = &g {
            if let Some((group, member)) = spore.split_once('/') {
                let local = self.unfolded.get(group).is_some_and(|inside|
                        weave.is_some_and(|w| crate::weave::same_home(w, inside))
                        && inside.context.strip_prefix("rig/group:") == Some(group)
                        && inside.spores.iter().find(|s| s.id == member)
                            .and_then(crate::weave::event_outlet).is_some_and(|out| out.id == *item));
                if local { return (took, g); }
            }
        }
        (took, g.and_then(|g| self.screen(g)))
    }

    fn handle_inner(&mut self, e: Event, weave: Option<&Weave>) -> (bool, Option<Gesture>) {
        match e {
            Event::Wheel { at: (x, y), delta: (dx, dy), fingers, pinch } => {
                if !self.over(x, y) {
                    return (false, None);
                }
                self.touched = true;
                match fingers && !pinch {
                    true => self.view.pan_by((dx * 40.0, dy * 40.0)),
                    false => {
                        let at = self.local(x, y);
                        self.view.zoom_at(at, dy)
                    }
                }
                (true, None)
            }
            Event::Grab { at: (x, y) } => {
                if !self.over(x, y) {
                    return (false, None);
                }
                self.grab = Some((x, y));
                self.touched = true;
                (true, None)
            }
            Event::Drag { at: (x, y) } => {
                if let Some(drag) = &mut self.control_drag {
                    let fine = if self.shift { 0.1 } else { 1.0 };
                    let delta = f64::from((x - drag.at.0) - (y - drag.at.1));
                    let value = (drag.value + delta * (drag.max - drag.min) * fine / 150.0).clamp(drag.min, drag.max);
                    let changed = value != drag.value;
                    drag.value = value;
                    drag.at = (x, y);
                    return (true, changed.then(|| set(drag)));
                }
                if let Some((gx, gy)) = self.grab {
                    self.view.pan_by((x - gx, y - gy));
                    self.grab = Some((x, y));
                }
                self.box_move((x, y));
                (self.grab.is_some() || self.boxing.is_some(), None)
            }
            Event::Release => {
                if self.control_drag.take().is_some() {
                    return (true, None);
                }
                let took = self.grab.is_some() || self.boxing.is_some();
                self.grab = None;
                self.box_end();
                (took, None)
            }
            Event::Space(down) => {
                self.space = down;
                (down, None)
            }
            Event::Shift(down) => {
                self.shift = down;
                (false, None)
            }
            Event::Key { key, at } => self.key(key, at, weave),
            Event::DoublePress { hit: Hit::Node(i) } => enter(weave, self.drawn.get(i).map(|(id, _)| id.as_str())),
            Event::DoublePress { .. } => (false, None),
            Event::Context { hit: Hit::Node(i) | Hit::NodeAlso(i) | Hit::More(i) | Hit::Play(i), at } => self.menu(weave, i, at),
            Event::Context { hit: Hit::GroupName(k) | Hit::GroupFold(k), at } => match unfolded_group(weave, k) {
                Some(id) => (true, Some(Gesture::Menu { spore: id, at })),
                None => (false, None),
            },
            Event::Context { .. } => (false, None),
            Event::Press { hit, at } => self.press(hit, at, weave),
        }
    }

    fn key(&mut self, key: Key, (x, y): (f32, f32), weave: Option<&Weave>) -> (bool, Option<Gesture>) {
        match key {
            Key::Enter => enter(weave, self.focus.as_deref()),
            Key::Tab if !self.order.is_empty() => {
                let len = self.order.len();
                let at = self.focus.as_ref().and_then(|f| self.order.iter().position(|&i| self.drawn.get(i).is_some_and(|(id, _)| id == f)));
                let next = match (at, self.shift) {
                    (None, false) => 0,
                    (None, true) => len - 1,
                    (Some(k), false) => (k + 1) % len,
                    (Some(k), true) => (k + len - 1) % len,
                };
                if let Some(id) = self.id(self.order[next]) {
                    self.focus_on(id);
                }
                (true, None)
            }
            Key::Escape if !self.selected.is_empty() => {
                self.selected.clear();
                self.focus = None;
                (true, None)
            }
            Key::Frame if self.over(x, y) => {
                self.fit();
                (true, None)
            }
            Key::Group if !self.selected.is_empty() && self.over(x, y) => self.press(Hit::Group, (x, y), None),
            Key::Back => match self.back.pop() {
                Some(level) => {
                    self.returning = Some(level.clone());
                    (true, Some(Gesture::Level(level)))
                }
                None => (false, None),
            },
            Key::Menu => match self.focus.as_ref().and_then(|f| self.drawn.iter().position(|(id, _)| id == f)) {
                Some(i) => {
                    let r = self.drawn[i].1;
                    self.menu(weave, i, (r.x, r.y + r.h))
                }
                None => (false, None),
            },
            _ => (false, None),
        }
    }

    /// spore `i`'s menu at `at`: it becomes the focused one (the selection kept when it is in it)
    fn menu(&mut self, weave: Option<&Weave>, i: usize, at: (f32, f32)) -> (bool, Option<Gesture>) {
        let Some(id) = self.id(i).filter(|id| weave.is_some_and(|w| w.spores.iter().any(|spore| &spore.id == id))) else { return (false, None) };
        if self.selected.contains(&id) {
            self.focus = Some(id.clone());
        } else {
            self.focus_on(id.clone());
        }
        (true, Some(Gesture::Menu { spore: id, at }))
    }

    /// F or Fit: the selected spores framed, or everything when none is
    pub fn fit(&mut self) {
        let picked: Vec<Rect> = self.drawn.iter().filter(|(id, _)| self.selected.contains(id)).map(|(_, r)| *r).collect();
        match picked.is_empty() {
            true => self.frame(),
            false => self.frame_on(graph::bounds_of(picked)),
        }
        self.touched = true;
    }

    fn press(&mut self, hit: Hit, at: (f32, f32), weave: Option<&Weave>) -> (bool, Option<Gesture>) {
        let gesture = match hit {
            Hit::More(i) => return self.menu(weave, i, at),
            Hit::OpenEditor(i) => self.id(i).and_then(|id| {
                weave?.spores.iter().find(|spore| spore.id == id && spore.can_open_editor == Some(true))
                    .map(|spore| Gesture::OpenEditor(spore.address.clone()))
            }),
            Hit::Play(i) => self.id(i).and_then(|id| {
                let spore = weave?.spores.iter().find(|spore| spore.id == id)?;
                let item = crate::weave::event_outlet(spore)?.id.clone();
                self.flash = Some((id.clone(), self.secs));
                Some(Gesture::Fire { spore: id, item })
            }),
            Hit::Control(node, item, action) => self.press_control(weave, node, item, action, at),
            Hit::Text(node, item) => self.id(node).and_then(|spore| {
                let item = weave?.spores.iter().find(|known| known.id == spore)?.interface.as_ref()?.items.get(item)?.id.clone();
                self.focus_on(spore.clone());
                Some(Gesture::Text { spore, item })
            }),
            Hit::HiddenPorts(i) => {
                if let Some(id) = self.id(i) {
                    if !self.opened_ports.remove(&id) {
                        self.opened_ports.insert(id);
                    }
                }
                None
            }
            Hit::Stub(i) => weave.and_then(|w| w.stubs.get(i))
                .filter(|stub| stub.signal != protocol::spore_network::Signal::Audio)
                .and_then(|stub| stub.far.clone()).map(Gesture::Follow),
            Hit::Level(i) => weave.and_then(|w| w.levels.get(i)).map(|level| Gesture::Level(level.address.clone())),
            Hit::Flow(d) => {
                self.direction = d;
                None
            }
            Hit::Fit => {
                self.fit();
                None
            }
            Hit::Canvas => {
                self.box_start(at);
                None
            }
            Hit::Node(i) => self.id(i).map(|id| {
                self.focus_on(id.clone());
                Gesture::TakeSpore { id, from: at }
            }),
            Hit::NodeAlso(i) => {
                if let Some(id) = self.id(i) {
                    match self.selected.iter().position(|s| *s == id) {
                        Some(k) => {
                            self.selected.remove(k);
                        }
                        None => {
                            self.selected.push(id.clone());
                            self.flash = Some((id.clone(), self.secs));
                            self.ask_tone(&id);
                            self.focus = Some(id);
                        }
                    }
                }
                None
            }
            Hit::Pin(i, out, k) => Some(Gesture::TakePin((i, out, k))),
            Hit::Fold(i) => self.id(i).map(Gesture::Fold),
            Hit::Group => Some(Gesture::Group(self.selected.iter().filter(|s| !s.starts_with(PILL)).cloned().collect())),
            Hit::Note => Some(Gesture::Note(self.focus.clone().or_else(|| self.selected.first().cloned()).filter(|s| !s.starts_with(PILL)))),
            Hit::GroupName(k) | Hit::GroupColour(k) | Hit::GroupFold(k) if unfolded_group(weave, k).is_some() => {
                if let (Hit::GroupFold(_), Some(id)) = (hit, unfolded_group(weave, k)) {
                    self.fold(id.strip_prefix(crate::weave::UNFOLDED).unwrap_or_default());
                }
                None
            }
            Hit::GroupName(k) => Some(Gesture::RenameGroup(k)),
            Hit::GroupColour(k) => Some(Gesture::RecolourGroup(k)),
            Hit::GroupFold(k) => Some(Gesture::FoldGroup(k)),
            Hit::NoteText(k) => Some(Gesture::EditNote(k)),
        };
        (true, gesture)
    }

    fn press_control(&mut self, weave: Option<&Weave>, node: usize, item: usize, action: Control, at: (f32, f32)) -> Option<Gesture> {
        let w = weave?;
        let id = &self.drawn.get(node)?.0;
        let spore = w.spores.iter().find(|spore| &spore.id == id)?;
        let item = spore.interface.as_ref()?.items.get(item)?;
        if item.signal == Signal::Audio || !spore.faces.as_ref().and_then(|face| face.spore.as_ref()).map_or_else(
            || crate::weave::default_control(item) == Some(action),
            |face| face.iter().any(|row| row.item == item.id && row.control == Some(action)),
        ) {
            return None;
        }
        if action == Control::Button {
            return Some(Gesture::Fire { spore: id.clone(), item: item.id.clone() });
        }
        let index = crate::weave::visible_ports(w, spore, self.opened_ports.contains(id))
            .filter(|p| p.dir == item.dir).position(|p| p.id == item.id);
        let value = self.graph.nodes.get(node).zip(index).and_then(|(node, i)| {
            let pins = match item.dir { Direction::In => &node.ins, Direction::Out => &node.outs };
            pins.get(i)?.value.as_deref()?.parse::<f64>().ok()
        }).or(item.value).or(item.default).unwrap_or(0.0);
        if action == Control::Toggle {
            let (min, max) = (item.min.unwrap_or(0.0), item.max.unwrap_or(1.0));
            if min > max { return None; }
            let next = if value >= min * 0.5 + max * 0.5 { min } else { max };
            return (next != value).then(|| Gesture::Set { spore: id.clone(), item: item.id.clone(), value: next });
        }
        if matches!(action, Control::Knob | Control::Scrub) {
            let min = item.min.unwrap_or(0.0);
            let max = item.max.unwrap_or(1.0);
            if min <= max {
                self.control_drag = Some(ControlDrag { spore: id.clone(), item: item.id.clone(), at, value: value.clamp(min, max), min, max });
            }
        }
        None
    }
}

fn set(drag: &ControlDrag) -> Gesture {
    Gesture::Set { spore: drag.spore.clone(), item: drag.item.clone(), value: drag.value }
}

/// group `k` of the canvas when it frames an unfolded spore's inside: its id (`unfold:<spore>`)
fn unfolded_group(weave: Option<&Weave>, k: usize) -> Option<String> {
    let group = weave?.canvas.as_ref()?.groups.as_ref()?.get(k)?;
    group.id.starts_with(crate::weave::UNFOLDED).then(|| group.id.clone())
}

fn enter(weave: Option<&Weave>, id: Option<&str>) -> (bool, Option<Gesture>) {
    let target = weave.zip(id)
        .and_then(|(w, id)| w.spores.iter().find(|s| s.id == id))
        .and_then(|spore| spore.enter.clone());
    (target.is_some(), target.map(Gesture::Enter))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// three spores drawn in a row on a 400 × 300 canvas
    fn three() -> State {
        let r = |x: f32| Rect { x, y: 10.0, w: 40.0, h: 20.0 };
        State {
            canvas: Rect { x: 0.0, y: 0.0, w: 400.0, h: 300.0 },
            drawn: vec![("a".into(), r(10.0)), ("b".into(), r(80.0)), ("c".into(), r(150.0))],
            order: vec![0, 1, 2],
            ..State::default()
        }
    }

    #[test]
    fn knob_drags_stay_in_range_and_a_button_fires() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let source = file["weaves"].as_array().unwrap().iter().find(|w| w["context"] == "rig:catpope").unwrap();
        let mut w: Weave = serde_json::from_value(source.clone()).unwrap();
        let spore = &mut w.spores[0];
        spore.faces.as_mut().unwrap().spore.as_mut().unwrap()[0].control = Some(Control::Button);
        spore.interface.as_mut().unwrap().items[1].max = Some(1.0);
        spore.interface.as_mut().unwrap().items[1].default = Some(0.5);
        let id = spore.id.clone();
        let mut s = State { drawn: vec![(id.clone(), Rect::default())], ..State::default() };
        let at = (0.0, 0.0);
        let knob = Hit::Control(0, 1, Control::Knob);
        s.handle_weave(Event::Press { hit: knob, at }, Some(&w));
        let expect = |value| Some(Gesture::Set { spore: id.clone(), item: "brightness".into(), value });
        assert_eq!(s.handle_weave(Event::Drag { at: (300.0, 0.0) }, Some(&w)).1, expect(1.0));
        assert_eq!(s.handle_weave(Event::Drag { at: (-300.0, 0.0) }, Some(&w)).1, expect(0.0));
        assert_eq!(s.handle_weave(Event::Release, Some(&w)).1, None);
        s.handle_weave(Event::Press { hit: knob, at }, Some(&w));
        assert_eq!(s.handle_weave(Event::Drag { at }, Some(&w)).1, None);
        assert_eq!(s.handle_weave(Event::Release, Some(&w)).1, None);
        assert!(s.control_drag.is_none());
        let fire = Hit::Control(0, 0, Control::Button);
        assert_eq!(s.handle_weave(Event::Press { hit: fire, at }, Some(&w)).1,
                   Some(Gesture::Fire { spore: id, item: "notes".into() }));
    }

    #[test]
    fn editor_press_and_enter_follow_independent_card_actions() {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let mut w: Weave = serde_json::from_value(file["weaves"][0].clone()).unwrap();
        w.spores[1].can_open_editor = None;
        let mut s = State::default();
        let r = Rect { x: 0.0, y: 0.0, w: 10.0, h: 10.0 };
        s.drawn = w.spores.iter().map(|spore| (spore.id.clone(), r)).collect();
        let at = (5.0, 5.0);
        for (i, spore) in w.spores.iter().enumerate() {
            let editor = s.handle_weave(Event::Press { hit: Hit::OpenEditor(i), at }, Some(&w)).1;
            assert_eq!(editor, (i == 0).then(|| Gesture::OpenEditor(spore.address.clone())));
            let hit = Hit::Node(i);
            let expected = spore.enter.clone().map(Gesture::Enter);
            assert!(matches!(s.handle_weave(Event::Press { hit, at }, Some(&w)).1, Some(Gesture::TakeSpore { .. })));
            assert_eq!(s.handle_weave(Event::DoublePress { hit }, Some(&w)).1, expected);
            assert_eq!(s.handle_weave(Event::Key { key: Key::Enter, at }, Some(&w)).1, expected);
        }
    }

    #[test]
    fn tab_moves_the_focus_round_and_shift_goes_back_escape_lets_go() {
        let mut s = three();
        let at = (5.0, 5.0);
        s.handle(Event::Key { key: Key::Tab, at });
        assert_eq!(s.focus.as_deref(), Some("a"));
        s.handle(Event::Key { key: Key::Tab, at });
        s.handle(Event::Key { key: Key::Tab, at });
        s.handle(Event::Key { key: Key::Tab, at });
        assert_eq!(s.focus.as_deref(), Some("a"), "round again");
        s.handle(Event::Shift(true));
        s.handle(Event::Key { key: Key::Tab, at });
        assert_eq!((s.focus.as_deref(), s.selected.clone()), (Some("c"), vec!["c".to_string()]));
        assert_eq!(s.handle(Event::Key { key: Key::Escape, at }), (true, None));
        assert!(s.selected.is_empty() && s.focus.is_none());
    }

    #[test]
    fn a_press_selects_shift_adds_and_what_the_host_does_comes_back() {
        let mut s = three();
        let at = (20.0, 20.0);
        assert_eq!(s.handle(Event::Press { hit: Hit::Node(1), at }).1, Some(Gesture::TakeSpore { id: "b".into(), from: at }));
        s.handle(Event::Press { hit: Hit::NodeAlso(2), at });
        assert_eq!(s.selected, ["b", "c"]);
        assert_eq!(s.handle(Event::Press { hit: Hit::Group, at }).1, Some(Gesture::Group(vec!["b".into(), "c".into()])));
        assert_eq!(s.handle(Event::Press { hit: Hit::Fold(0), at }).1, Some(Gesture::Fold("a".into())));
        assert_eq!(s.handle(Event::Wheel { at: (900.0, 900.0), delta: (0.0, 1.0), fingers: false, pinch: false }), (false, None), "off the canvas");
    }
}

#[cfg(test)]
#[test]
fn back_returns_to_the_level_gone_from_and_going_back_is_no_new_step() {
    let mut s = State::default();
    let back = |s: &mut State| s.handle(Event::Key { key: Key::Back, at: (0.0, 0.0) });
    assert_eq!(back(&mut s), (false, None), "nowhere to go back to");
    s.arrived("network", "toon:sandbox");
    s.arrived("toon:sandbox", "deck:left/scene:nave");
    assert_eq!(back(&mut s), (true, Some(Gesture::Level("toon:sandbox".into()))));
    s.arrived("deck:left/scene:nave", "toon:sandbox");
    assert_eq!(s.back, ["network"], "arriving by Back adds no step");
    assert_eq!(back(&mut s), (true, Some(Gesture::Level("network".into()))));
    s.arrived("toon:sandbox", "toon:catpope");
    assert_eq!(s.returning, None, "an arrival elsewhere lets the pending Back go");
    assert_eq!(s.back, ["toon:sandbox"]);
    s.returning = Some("toon:sandbox".into());
    s.rescope();
    assert!(s.back.is_empty() && s.returning.is_none(), "another scope starts its own way back");
}
