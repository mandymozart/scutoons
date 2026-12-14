use std::collections::BTreeMap;

use deck_kit::base::{draw::DrawList, tokens::Tokens};
use deck_kit::editor::controls::Rect;
use deck_space::rig::Bundle;
use deck_spores::{
    Hit, State,
    host::{Canvas, Head, Host},
    hand::{DropTarget, LetGo, WireIntent, WirePreview},
    input::{Event, Gesture},
    menu::{self, Action, Line},
    results::{edit as result_edit, rig as result_rig},
    view,
    weave,
};
use protocol::spore_checks::{Candidate, SporeAddition, WireRefusal};
use protocol::spore_network::{Control, Direction, End, FaceEntry, Point, Signal, Weave};
use protocol::spore_text::Language;
use deck_space::rig::spore_face::AuthoredFaces;

#[derive(Clone)]
enum FacePress {
    Open,
    Slot,
    Include(String),
    Port(usize),
    Up(usize),
    Style(usize),
    Reset,
}

/// A member of an unfolded group held by the pointer: the host's one carry of that one spore and the pixels per rem
/// it was taken at; its let-go is the group's `move_spore_in_group`.
type InsideDrag = (deck_spores::host::Carry, f32);

/// One canvas frame's place and clock (#1226 U12): the panel's rectangle, the pointer and the seconds drawn with, so
/// `RigSpores::draw` keeps a short argument list.
#[derive(Clone, Copy)]
pub(crate) struct Frame {
    pub(crate) area: Rect,
    pub(crate) cursor: (f32, f32),
    pub(crate) secs: f32,
}

/// Where the held member would stand were it let go at `at`: its id and place (rems); none below the drag step.
fn inside_at(drag: &InsideDrag, at: (f32, f32)) -> Option<(String, Point)> {
    drag.0.moves(at, drag.1)?.into_iter().next()
}

/// What the host asks of the rig: it only reads the drawn rig, so a press may take a pin when it may be edited and
/// never a spore to carry (its let-go is the bundle's own).
struct Gate {
    edit: bool,
}

impl Canvas for Gate {
    fn command(&mut self, _: deck_spores::authoring::edit::Command) -> bool {
        false
    }
    fn read_only(&mut self) -> bool {
        !self.edit
    }
    fn say(&mut self, _: String) {}
    fn authored(&self, _: &deck_spores::weave::Drawn, _: &str) -> bool {
        false
    }
}

/// The rig's head says nothing beside the host's controls.
struct NoWords;

impl Head for NoWords {
    fn width(&self, _: &DrawList, _: &Tokens) -> f32 {
        0.0
    }
    fn draw(&mut self, _: &mut DrawList, _: &Tokens, _: Rect, _: (f32, f32)) {}
}

pub(crate) struct CardMenu {
    pub revision: u64,
    pub spore: String,
    pub at: (f32, f32),
    pub lines: Vec<Line>,
}

type ResultMenu = ((f32, f32), Vec<(result_edit::Row, result_edit::Command)>);

#[derive(Default)]
pub struct RigSpores {
    language: Language,
    host: Host,
    basis: Option<Bundle>,
    /// the rigs the open rig carries as the last draw saw them (#1226 U9): their bundles keyed by subject; a change is a
    /// new play, so the canvas's level is projected again
    parts_seen: Option<BTreeMap<String, Bundle>>,
    level: Option<Weave>,
    context: String,
    area: Option<Rect>,
    preview: Option<WirePreview>,
    border_preview: BTreeMap<String, Result<(), String>>,
    inside_drag: Option<InsideDrag>,
    card_menu: Option<CardMenu>,
    revision: u64,
    result_pointer: result_edit::Pointer,
    result_rem: f32,
    result_edit: Option<result_edit::Command>,
    result_menu: Option<ResultMenu>,
    add: Option<deck_spores::add::Offer>,
    left_pressed: bool,
    last_press: Option<(Hit, std::time::Instant)>,
    pending: Option<Gesture>,
    pub body_target: Option<(String, String, String)>,
    face_open: bool,
    face_inspector: bool,
    face_scroll: usize,
    face_hits: Vec<(Rect, FacePress)>,
    face_change: Option<(String, Option<AuthoredFaces>)>,
    pub toon: Option<String>,
    /// #1212: the deck scenes the host knows and their enabled targets, offered on a track's list
    pub target_scenes: Vec<deck_spores::registry::SceneTargets>,
}

impl RigSpores {
    pub fn with_language(language: Language) -> Self {
        Self { language, ..Self::default() }
    }

    pub fn clear_area(&mut self) {
        self.area = None;
    }

    pub fn at(&self, cursor: (f32, f32)) -> bool {
        self.area.is_some_and(|area| area.has(cursor.0, cursor.1))
    }

    /// Coordinates from the last painted frame, for the editor's scripted gestures.
    pub(crate) fn pin_point(&self, address: &str, out: bool) -> Option<(f32, f32)> {
        let (node, label) = address.rsplit_once('.')?;
        let graph = &self.host.drawn.as_ref()?.graph;
        let i = graph.nodes.iter().position(|n| n.id == node)?;
        let pins = if out {
            &graph.nodes[i].outs
        } else {
            &graph.nodes[i].ins
        };
        let k = pins.iter().position(|p| p.label == label)?;
        let (_, r) = self.host.state.pins.iter().find(|(at, _)| *at == (i, out, k))?;
        Some((r.x + r.w / 2., r.y + r.h / 2.))
    }

    pub(crate) fn card_point(&self, id: &str) -> Option<(f32, f32)> {
        self.hit_point(Hit::Node(self.host.drawn.as_ref()?.graph.node(id)?))
    }

    pub(crate) fn border_point(&self, path: &str) -> Option<(f32, f32)> {
        let w = &self.host.drawn.as_ref()?.weave;
        let edge = w.threads.iter().find(|edge| edge.home.as_ref().is_some_and(|home| home.path == path))?;
        self.hit_point(Hit::Stub(w.stubs.iter().position(|stub| stub.thread == edge.id)?))
    }

    fn hit_point(&self, target: Hit) -> Option<(f32, f32)> {
        let (r, _) = self.host.hits.iter().find(|(_, hit)| *hit == target)?;
        for y in [0.18, 0.52, 0.78] {
            for x in [0.35, 0.62, 0.15, 0.83] {
                let at = (r.x + r.w * x, r.y + r.h * y);
                if self.at(at) && !self.face_hits.iter().any(|(r, _)| r.has(at.0, at.1))
                    && self.host.hits.iter().rev().find(|(r, _)| r.has(at.0, at.1)).is_some_and(|(_, hit)| *hit == target)
                {
                    return Some(at);
                }
            }
        }
        None
    }

    pub(crate) fn result_point(&self, id: &str) -> Option<(f32, f32)> {
        let drawn = self.host.drawn.as_ref()?;
        self.host.hits.iter().find_map(|(rect, hit)| {
            if !matches!(hit, Hit::Node(_) | Hit::GroupName(_)) { return None; }
            (result_edit::target(&self.host.state, &drawn.weave, *hit).as_deref() == Some(id))
                .then_some((rect.x + rect.w * 0.5, rect.y + rect.h * 0.5))
        })
    }

    pub(crate) fn result_pixels_per_rem(&self) -> f32 {
        self.result_rem * self.host.state.view.zoom
    }

    pub(crate) fn play_point(&self, spore: &str) -> Option<(f32, f32)> {
        self.hit_point(Hit::Play(self.host.drawn.as_ref()?.graph.node(spore)?))
    }

    pub(crate) fn control_point(&self, spore: &str, item: &str) -> Option<(f32, f32)> {
        let drawn = self.host.drawn.as_ref()?;
        let node = drawn.graph.nodes.iter().position(|n| n.id == spore)?;
        let slot = drawn
            .weave
            .spores
            .iter()
            .find(|s| s.id == spore)?
            .interface
            .as_ref()?
            .items
            .iter()
            .position(|i| i.id == item)?;
        let (rect, _) = self
            .host
            .hits
            .iter()
            .find(|(_, hit)| matches!(hit, Hit::Control(n, i, _) if *n == node && *i == slot))?;
        Some((rect.x + rect.w * 0.5, rect.y + rect.h * 0.5))
    }

    pub(crate) fn wire_point(&self, from: &str, to: &str) -> Option<(f32, f32)> {
        let drawn = self.host.drawn.as_ref()?;
        let edge = drawn.graph.links.iter().position(|wire| {
            let a = &drawn.graph.nodes[wire.from.0];
            let b = &drawn.graph.nodes[wire.to.0];
            format!("{}.{}", a.id, a.outs[wire.from.1].label) == from
                && format!("{}.{}", b.id, b.ins[wire.to.1].label) == to
        })?;
        let (_, wire) = self.host.state.wires.iter().find(|(index, _)| *index == edge)?;
        let points = wire.points();
        points.get(points.len() / 2).copied()
    }

    pub(crate) fn blank_point(&self, away: (f32, f32)) -> Option<(f32, f32)> {
        let canvas = self.host.state.canvas;
        let lifted = self.host.hand.hand().and_then(|hand| hand.lifted);
        (1..8).flat_map(|x| (1..8).map(move |y| (canvas.x + canvas.w * x as f32 / 8., canvas.y + canvas.h * y as f32 / 8.)))
            .find(|at| (at.0 - away.0).hypot(at.1 - away.1) >= deck_spores::pick::DRAG
                && !self.face_hits.iter().any(|(rect, _)| rect.has(at.0, at.1))
                && DropTarget::at(&self.host.hits, &self.host.state.wires, *at, lifted) == DropTarget::Blank)
    }

    pub(crate) fn frame_pins(&mut self, from: &str, to: &str) {
        if let (Some(a), Some(b)) = (self.pin_point(from, true), self.pin_point(to, false)) {
            let canvas = self.host.state.canvas;
            let center = ((a.0 + b.0) / 2. - canvas.x, (a.1 + b.1) / 2. - canvas.y);
            let ratio = (canvas.w * 0.55 / (a.0 - b.0).abs().max(1.))
                .min(canvas.h * 0.48 / (a.1 - b.1).abs().max(1.));
            self.host.state
                .view
                .zoom_to(center, (self.host.state.view.zoom * ratio).min(1.2));
            self.host.state
                .view
                .pan_by((canvas.w / 2. - center.0, canvas.h / 2. - center.1));
            self.host.state.touched = true;
        }
    }

    fn member<'a>(&'a self, id: &'a str) -> Option<(&'a str, &'a str)> {
        let group = self.host.state.unfolded_around(id)?;
        let member = id.strip_prefix(group)?.strip_prefix('/')?;
        self.basis.as_ref()?.rig.spore_groups.iter()
            .any(|authored| authored.id == group && authored.members.iter().any(|id| id == member))
            .then_some((group, member))
    }

    fn cancel_drag(&mut self) {
        self.host.cancel();
        self.preview = None;
        self.border_preview.clear();
        self.inside_drag = None;
        self.host.state.moving_inside = None;
    }

    fn cancel_result_drag(&mut self) -> bool {
        self.result_pointer.cancel() | self.result_edit.take().is_some()
    }

    fn redraw_level(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.cancel_drag();
        self.cancel_result_drag();
        self.host.state.cancel_control_drag();
        self.host.state.grab = None;
        self.host.state.boxing = None;
        self.pending = None;
        self.face_change = None;
        self.add = None;
        self.card_menu = None;
        self.result_menu = None;
        self.last_press = None;
        self.host.hits.clear();
        self.face_hits.clear();
        self.host.drawn = self.level.as_ref().map(|level| {
            let weave = weave::with_unfolded(level, &self.host.state.unfolded);
            let startup = deck_spores::startup::read_only(level);
            weave::graph_with_language(&weave, &self.host.state.opened_ports, self.language, &startup)
        });
        let shown = |id: &str| self.host.drawn.as_ref().is_some_and(|drawn| drawn.graph.node(id).is_some());
        self.host.state.selected.retain(|id| shown(id));
        if self.host.state.focus.as_deref().is_some_and(|id| !shown(id)) {
            self.host.state.focus = None;
            self.face_open = false;
        }
    }

    fn refresh_ports(&mut self) {
        if let Some(drawn) = &mut self.host.drawn {
            *drawn = drawn.with_ports(&self.host.state.opened_ports, self.language);
        }
    }

    pub(crate) fn navigate(&mut self, address: &str) {
        let Some(drawn) = &self.host.drawn else { return };
        if !drawn.weave.levels.iter().any(|level| level.address == address)
            && !drawn.weave.spores.iter().any(|spore| spore.enter.as_deref() == Some(address)) {
            return;
        }
        self.context = if let Some(track) = address.strip_prefix("rig/track:") {
            track.to_string()
        } else if let Some(node) = address.strip_prefix("rig/module:") {
            node.to_string()
        } else {
            address.strip_prefix("rig/").unwrap_or_default().to_string()
        };
        self.host.state = State::with_menus();
        self.level = None;
        self.redraw_level();
        self.basis = None;
        self.body_target = None;
    }

    pub fn draw(&mut self, d: &mut DrawList, t: &Tokens, bundle: &Bundle, parts: &BTreeMap<String, Bundle>, frame: Frame) {
        let Frame { area, cursor, secs } = frame;
        if self.basis.as_ref() != Some(bundle) || self.parts_seen.as_ref() != Some(parts) {
            if self.basis.as_ref().is_some_and(|old| old.rig.subject != bundle.rig.subject) {
                self.host.state = State::with_menus();
                self.context.clear();
                self.face_open = false;
            }
            self.host.state.menus = true;
            self.body_target = None;
            self.basis = Some(bundle.clone());
            self.parts_seen = Some(parts.clone());
            self.level = result_rig::project_with_parts(bundle, &self.context, self.language, parts).or_else(|_| {
                self.context.clear();
                result_rig::project_with_parts(bundle, "", self.language, parts)
            }).ok();
            let groups: BTreeMap<_, _> = self.level.iter().flat_map(|w| &w.spores).filter_map(|spore| {
                let address = spore.enter.as_deref()?.strip_prefix("rig/")?;
                (spore.kind == "group").then(|| (spore.id.clone(), address))
            }).collect();
            self.host.state.unfoldable = Some(groups.keys().cloned().collect());
            self.host.state.unfolded.retain(|id, inside| {
                let Some(fresh) = groups.get(id).and_then(|address| result_rig::project_with_parts(bundle, address, self.language, parts).ok()) else { return false };
                *inside = fresh;
                true
            });
            self.redraw_level();
        }
        self.area = Some(area);
        self.host.hits.clear();
        self.face_hits.clear();
        let Some(drawn) = &self.host.drawn else { return };
        self.result_rem = t.size.rem(1.0);
        let preview = self.result_pointer.preview(cursor).and_then(|edit| result_edit::preview_canvas(&drawn.weave, edit));
        self.host.state.secs = secs;
        self.host.german = matches!(self.language, Language::German);
        self.host.flow = Some(secs);
        let (shown, borders) = (&self.preview, &self.border_preview);
        self.host.draw_over(d, t, area, cursor, preview.as_ref(), &mut NoWords, &mut |d, laid, host| {
            let (Some(hand), Some(drawn)) = (host.hand.hand(), host.drawn.as_ref()) else { return };
            view::paint_hand(d, t, &laid.cam, &host.state, hand, shown.as_ref(), cursor);
            view::paint_border_targets(d, t, laid, |index| drawn.weave.stubs.get(index)
                .is_some_and(|stub| borders.get(&stub.thread).is_some_and(Result::is_ok)));
        });
        self.draw_face(d, t, area);
    }

    fn face_spore(&self) -> Option<&protocol::spore_network::Spore> {
        let id = self.host.state.focus.as_deref()?;
        self.level.as_ref()?.spores.iter().find(|spore| spore.id == id && spore.interface.is_some())
    }

    fn draw_face(&mut self, d: &mut DrawList, t: &Tokens, area: Rect) {
        let Some(spore) = self.face_spore().cloned() else { return };
        let row = t.size.row;
        if !self.face_open || area.h < row * 3.0 {
            if let Some(rect) = deck_kit::editor::controls::pills(d, t, area.x, area.y + area.h - row, row, &["Face"], usize::MAX).into_iter().next() {
                self.face_hits.push((rect, FacePress::Open));
            }
            return;
        }
        let face = authored_face(&spore);
        let rows = if self.face_inspector { face.inspector } else { face.spore }.unwrap_or_else(|| default_face_rows(&spore));
        let available = spore.interface.as_ref().map_or(0, |interface| interface.items.len());
        let room = ((area.h * 0.55 / row) as usize).max(2);
        let count = available.min(room - 1);
        self.face_scroll = self.face_scroll.min(available.saturating_sub(count));
        let y0 = area.y + area.h - row * (count + 1) as f32;
        let top = if self.face_inspector { "Inspector face" } else { "Spore face" };
        d.rect(area.x, y0, area.w, area.y + area.h - y0, t.color.control);
        self.face_hits.extend(deck_kit::editor::controls::pills(d, t, area.x, y0, row, &[top, "Reset", "Close"], usize::MAX)
            .into_iter().zip([FacePress::Slot, FacePress::Reset, FacePress::Open]));
        let items = spore.interface.as_ref().unwrap();
        let ordered: Vec<_> = rows.iter().filter_map(|entry| items.items.iter().find(|item| item.id == entry.item))
            .chain(items.items.iter().filter(|item| !rows.iter().any(|row| row.item == item.id))).collect();
        for (line, item) in ordered.into_iter().skip(self.face_scroll).take(count).enumerate() {
            let y = y0 + row * (line + 1) as f32;
            let position = rows.iter().position(|entry| entry.item == item.id);
            let mut words = vec![if position.is_some() { "Remove" } else { "Add" }];
            let mut actions = vec![FacePress::Include(item.id.clone())];
            if let Some(index) = position {
                words.extend([if rows[index].port { "Port" } else { "No port" }, rows[index].control.map_or("Control", Control::as_str), "Up"]);
                actions.extend([FacePress::Port(index), FacePress::Style(index), FacePress::Up(index)]);
            }
            self.face_hits.extend(deck_kit::editor::controls::pills(d, t, area.x, y, row, &words, usize::MAX).into_iter().zip(actions));
            d.text(area.x + area.w * 0.62, y + row * 0.22, t.size.small, &item.label, t.color.text);
        }
    }

    fn choose_face(&mut self, action: FacePress) {
        if matches!(action, FacePress::Open) { self.face_open = !self.face_open; return; }
        if matches!(action, FacePress::Slot) { self.face_inspector = !self.face_inspector; return; }
        let Some(spore) = self.face_spore() else { return };
        let mut face = authored_face(spore);
        let slot = if self.face_inspector { &mut face.inspector } else { &mut face.spore };
        if matches!(action, FacePress::Reset) {
            *slot = None;
            let keep = face.spore.is_some() || face.inspector.is_some() || !face.body.is_empty();
            self.face_change = Some((spore.id.clone(), keep.then_some(face)));
            return;
        }
        let rows = slot.get_or_insert_with(|| default_face_rows(spore));
        match action {
            FacePress::Include(item) => {
                if let Some(index) = rows.iter().position(|row| row.item == item) { rows.remove(index); }
                else { rows.push(FaceEntry { item, port: true, control: None, anchor: None }); }
            }
            FacePress::Port(index) => rows[index].port = !rows[index].port,
            FacePress::Up(index) if index > 0 => rows.swap(index, index - 1),
            FacePress::Style(index) => {
                let item = spore.interface.as_ref().and_then(|interface| interface.items.iter().find(|item| item.id == rows[index].item));
                let choices: &[Control] = match item.map(|item| (item.signal, item.dir)) {
                    Some((Signal::Control, Direction::In)) => &[Control::Knob, Control::Scrub, Control::Toggle],
                    _ => &[],
                };
                rows[index].control = rows[index].control.and_then(|control| choices.iter().position(|choice| *choice == control))
                    .map_or_else(|| choices.first().copied(), |at| choices.get(at + 1).copied());
            }
            _ => return,
        }
        self.face_change = Some((spore.id.clone(), Some(face)));
    }

    pub fn press(&mut self, cursor: (f32, f32), shift: bool, alt: bool, edit: bool) -> bool {
        if !self.at(cursor) { return false; }
        self.cancel_drag();
        self.cancel_result_drag();
        self.left_pressed = true;
        if let Some((_, action)) = self.face_hits.iter().rev().find(|(rect, _)| rect.has(cursor.0, cursor.1)) {
            if edit { self.choose_face(action.clone()); }
            return true;
        }
        if self.host.drawn.is_none() { return true; }
        let hit = self.host.hit_at(cursor).unwrap_or(Hit::Canvas);
        if edit && alt {
            let Some(drawn) = &self.host.drawn else { return true };
            if let Hit::Control(node, item, _) = hit {
                self.body_target = drawn.graph.nodes.get(node)
                    .and_then(|node| self.level.as_ref()?.spores.iter().find(|spore| spore.id == node.id))
                    .and_then(|spore| Some((self.context.clone(), spore.id.clone(), spore.interface.as_ref()?.items.get(item)?.id.clone())));
                return true;
            }
            // an audio pin arms a socket pore on the body mesh the same way (#1157)
            if let Hit::Pin(node, out, k) = hit {
                self.body_target = drawn.graph.nodes.get(node)
                    .and_then(|node| drawn.weave.spores.iter().find(|spore| spore.id == node.id).map(|spore| (node.id.clone(), spore)))
                    .and_then(|(id, spore)| {
                        let dir = if out { Direction::Out } else { Direction::In };
                        weave::visible_ports(&drawn.weave, spore, self.host.state.opened_ports.contains(&id))
                            .filter(|port| port.dir == dir).nth(k)
                            .filter(|port| port.signal == Signal::Audio)
                            .map(|port| (self.context.clone(), id, port.id.clone()))
                    });
                return true;
            }
        }
        if edit && self.host.press_wire(&mut Gate { edit }, hit, cursor, shift) {
            self.preview = self.wire_preview();
            return true;
        }
        let Some(drawn) = &self.host.drawn else { return true };
        let now = std::time::Instant::now();
        let double = self.last_press.take().is_some_and(|(prior, at)| prior == hit && now.duration_since(at).as_millis() <= 350);
        let hit = match hit {
            Hit::Node(index) if shift && result_edit::target(&self.host.state, &drawn.weave, hit).is_some() => Hit::NodeAlso(index),
            other => other,
        };
        let event = if double && matches!(hit, Hit::Node(_)) {
            Event::DoublePress { hit }
        } else {
            self.last_press = Some((hit, now));
            Event::Press { hit, at: cursor }
        };
        if edit && !shift && matches!(event, Event::Press { hit: Hit::Node(_), .. }) {
            if let Hit::Node(i) = hit {
                let id = &drawn.graph.nodes[i].id;
                if self.member(id).is_some() {
                    self.inside_drag = self.host.state.inside_positions.get(id).map(|point| {
                        let carry = deck_spores::host::Carry { from: cursor, bases: vec![(id.clone(), point.clone())] };
                        (carry, self.host.scale())
                    });
                }
            }
        }
        let unfolding = self.host.state.unfolded.len();
        self.host.state.handle(Event::Shift(shift));
        if edit {
            let scale = self.result_rem * self.host.state.view.zoom;
            self.result_edit = self.result_pointer.press(&self.host.state, &drawn.weave, hit, cursor, scale);
            if self.result_edit.is_some() {
                return true;
            }
        }
        let gesture = self.host.press_event(&mut Gate { edit }, event, cursor);
        if self.host.hand.hand().is_some() {
            self.preview = self.wire_preview();
            self.border_preview = self.border_options();
        }
        match gesture {
            Some(Gesture::Enter(address) | Gesture::Level(address)) => self.navigate(&address),
            Some(Gesture::Menu { spore, at }) => self.offer_card_menu(spore, at),
            Some(gesture @ Gesture::Refused(_)) => self.pending = Some(gesture),
            Some(gesture @ Gesture::Fire { .. }) => self.pending = Some(gesture),
            Some(gesture @ (Gesture::Set { .. } | Gesture::Group(_))) if edit => self.pending = Some(gesture),
            _ => {}
        }
        if self.host.state.unfolded.len() != unfolding {
            self.redraw_level();
        } else if matches!(hit, Hit::HiddenPorts(_)) {
            self.refresh_ports();
        }
        true
    }

    pub fn take_fire(&mut self, bundle: &Bundle) -> Option<Result<String, String>> {
        if !matches!(self.pending, Some(Gesture::Fire { .. })) { return None; }
        let Some(Gesture::Fire { spore, item }) = self.pending.take() else { return None };
        if self.basis.as_ref() != Some(bundle) { return Some(Err("The rig changed.".into())); }
        Some(bundle.event_button(&self.context, &End { spore, port: item }))
    }

    pub fn pointer(&mut self, cursor: (f32, f32)) -> bool {
        if !self.left_pressed { return false; }
        if let Some(drag) = &self.inside_drag {
            self.host.state.moving_inside = inside_at(drag, cursor);
            self.host.state.touched |= self.host.state.moving_inside.is_some();
            return true;
        }
        self.host.moved(cursor);
        let (_, gesture) = self.host.state.handle_weave(Event::Drag { at: cursor }, self.host.drawn.as_ref().map(|drawn| &drawn.weave));
        if let Some(gesture @ (Gesture::Set { .. } | Gesture::Refused(_))) = gesture { self.pending = Some(gesture); }
        true
    }

    pub fn escape(&mut self) -> bool {
        let control = self.host.state.cancel_control_drag();
        if self.cancel_result_drag() {
            self.host.state.handle(Event::Release);
            return true;
        }
        if self.body_target.take().is_some() { return true; }
        if self.face_change.take().is_some() { return true; }
        if self.pending.take().is_some() { return true; }
        if self.inside_drag.is_none() && self.host.hand.hand().is_none() && !control { return false; }
        self.cancel_drag();
        self.host.state.handle(Event::Release);
        true
    }

    pub fn wheel(&mut self, cursor: (f32, f32), delta: (f32, f32), fingers: bool, pinch: bool) -> bool {
        if !self.at(cursor) { return false; }
        if self.face_open && self.face_hits.iter().any(|(rect, _)| rect.has(cursor.0, cursor.1)) {
            self.face_scroll = if delta.1 < 0.0 { self.face_scroll.saturating_add(1) } else { self.face_scroll.saturating_sub(1) };
            return true;
        }
        self.host.wheel_with(cursor, delta, fingers, pinch);
        true
    }

    pub fn take_release(&mut self, left: bool) -> bool {
        left && std::mem::take(&mut self.left_pressed)
    }

    fn touches_inside(&self, id: &str) -> bool {
        let inside = |spore| self.host.state.unfolded_around(spore).is_some();
        inside(id) || self.host.drawn.as_ref().is_some_and(|drawn| drawn.weave.threads.iter().any(|edge|
            edge.id == id && (inside(&edge.from.spore) || inside(&edge.to.spore))))
    }

    fn border_options(&self) -> BTreeMap<String, Result<(), String>> {
        let Some((from, group)) = self.host.drawn.as_ref().and_then(|drawn| {
            let mut from = self.host.hand.hand()?.outlet(drawn, &self.host.state.opened_ports)?;
            let (group, member) = self.member(&from.spore)?;
            let group = group.to_owned();
            from.spore = member.into();
            Some((from, group))
        }) else { return BTreeMap::new() };
        let Some(level) = &self.level else { return BTreeMap::new() };
        let Some(bundle) = &self.basis else { return BTreeMap::new() };
        let checks = bundle.group_outlets(&self.context, &group);
        level.stubs.iter().filter(|stub| stub.side == Direction::Out).map(|stub| {
            let result = checks.as_ref().map_err(Clone::clone)
                .and_then(|checks| checks.connect(&from, &stub.thread, self.language).map(|_| ()));
            (stub.thread.clone(), result)
        }).collect()
    }

    fn wire_preview(&self) -> Option<WirePreview> {
        let drawn = self.host.drawn.as_ref()?;
        let targets = self.host.hand.hand()?.targets(drawn, &self.host.state.opened_ports)?;
        let checks = self.basis.as_ref()?.spore_wire_checks(&self.context).ok()?;
        let from_inside = self.member(&targets.from.spore).is_some()
            || targets.lifted.as_deref().is_some_and(|thread| self.touches_inside(thread));
        let reasons = targets.ends().map(|to| {
            if from_inside || self.member(&to.spore).is_some() {
                Some(menu::refused_text(matches!(self.language, Language::German)).into())
            } else {
                checks.check(&targets.from, to, targets.lifted.as_deref(), self.language).err()
            }
        }).collect();
        targets.preview(reasons)
    }

    fn offer_add(&mut self, at: (f32, f32), from: Option<&End>, bundle: &Bundle, library: &[deck_spores::registry::LibraryItem]) -> Result<(), String> {
        if self.basis.as_ref() != Some(bundle) { return Err("The rig changed.".into()); }
        let candidates = deck_spores::registry::on_rig_with(&bundle.spore_wire_checks(&self.context)?, from, library, &self.target_scenes);
        if let Some(drawn) = &mut self.host.drawn {
            drawn.weave.toons = self.toon.as_ref().map(|toon| vec![toon.clone()]);
        }
        let Some(offer) = self.host.offer_add(from, at, &candidates, self.language) else { return Ok(()) };
        self.add = Some(offer.map_err(|why| why.sentence(self.language))?);
        Ok(())
    }

    fn check_menu(&self, bundle: &Bundle, revision: u64) -> Result<(), String> {
        if self.revision != revision || self.area.is_none() || self.basis.as_ref() != Some(bundle) {
            return Err("The rig changed while the menu was open.".into());
        }
        Ok(())
    }

    pub fn context(&mut self, at: (f32, f32), bundle: &Bundle, edit: bool) -> bool {
        self.context_with_library(at, bundle, edit, &[])
    }

    /// The right click with the Library items the host holds.
    pub fn context_with_library(&mut self, at: (f32, f32), bundle: &Bundle, edit: bool, library: &[deck_spores::registry::LibraryItem]) -> bool {
        if !self.at(at) { return false; }
        if self.basis.as_ref() != Some(bundle) || self.host.hand.hand().is_some()
            || self.face_hits.iter().any(|(rect, _)| rect.has(at.0, at.1))
        {
            return true;
        }
        if edit {
            if let Some(drawn) = &self.host.drawn {
                if let Some(id) = self.host.hits.iter().rev().find(|(rect, _)| rect.has(at.0, at.1))
                    .and_then(|(_, hit)| result_edit::target(&self.host.state, &drawn.weave, *hit))
                {
                    let rows = result_edit::menu(&drawn.weave, &id, &self.host.state.selected);
                    if !rows.is_empty() {
                        self.result_menu = Some((at, rows));
                        return true;
                    }
                }
            }
        }
        if let Some(hit) = self.host.hits.iter().rev().find(|(rect, _)| rect.has(at.0, at.1)).map(|(_, hit)| *hit) {
            let (_, gesture) = self.host.state.handle_weave(Event::Context { hit, at }, self.host.drawn.as_ref().map(|drawn| &drawn.weave));
            if let Some(Gesture::Menu { spore, at }) = gesture {
                self.offer_card_menu(spore, at);
                return true;
            }
        }
        if edit && DropTarget::at(&self.host.hits, &self.host.state.wires, at, None) == DropTarget::Blank
        {
            // Opening an empty menu in a level without an insertion provider has no effect.
            let _ = self.offer_add(at, None, bundle, library);
        }
        true
    }

    fn offer_card_menu(&mut self, spore: String, at: (f32, f32)) {
        let Some(drawn) = &self.host.drawn else { return };
        let lines = menu::lines(&self.host.state, &drawn.weave, &spore, matches!(self.language, Language::German));
        self.card_menu = Some(CardMenu { revision: self.revision, spore, at, lines });
    }

    pub(crate) fn take_card_menu(&mut self) -> Option<CardMenu> {
        self.card_menu.take()
    }

    pub(crate) fn card_action(&mut self, bundle: &Bundle, revision: u64, spore: &str, action: Action) -> Result<(), String> {
        self.check_menu(bundle, revision)?;
        let Some(drawn) = &self.host.drawn else { return Ok(()) };
        let before = self.host.state.unfolded.len();
        match self.host.state.run(&drawn.weave, spore, action) {
            Some(Gesture::Enter(address)) => self.navigate(&address),
            Some(Gesture::Unfold { spore, address }) => {
                let Some(group) = address.strip_prefix("rig/group:") else { return Ok(()) };
                let inside = result_rig::project(bundle, &format!("group:{group}"), self.language).map_err(|why| format!("{why:#}"))?;
                self.host.state.unfold(&spore, inside);
                self.redraw_level();
            }
            _ if self.host.state.unfolded.len() != before => self.redraw_level(),
            _ => {}
        }
        Ok(())
    }

    pub fn take_result_menu(&mut self) -> Option<(u64, ResultMenu)> {
        self.result_menu.take().map(|menu| (self.revision, menu))
    }

    pub fn apply_result(&self, bundle: &Bundle, revision: u64, command: result_edit::Command) -> Result<Bundle, String> {
        if self.revision != revision || self.area.is_none() || self.basis.as_ref() != Some(bundle) {
            return Err("The rig changed while the menu was open.".into());
        }
        result_rig::edit(bundle, &self.context, command)
    }

    pub fn take_add_menu(&mut self) -> Option<(u64, deck_spores::add::Offer)> {
        Some((self.revision, self.add.take()?))
    }

    /// Apply a choice from the menu opened on this rig and level.
    pub fn apply_add(&self, bundle: &Bundle, revision: u64, candidate: &Candidate, near: Point, addition: &SporeAddition) -> Result<Bundle, String> {
        self.check_menu(bundle, revision)?;
        if self.host.drawn.is_none() { return Err("The rig canvas is no longer drawn.".into()); }
        let canvas = if self.context.is_empty() {
            format!("rig:{}", bundle.rig.subject)
        } else {
            format!("rig:{}/{}", bundle.rig.subject, self.context)
        };
        let mut next = deck_spores::add::land_on_rig(bundle, &self.context, &canvas, candidate, near, addition.wire.clone())?;
        if candidate.runs_here { return Ok(next); }

        let id = next.rig.spore_canvas[&self.context].spores.last().expect("the new stored spore").id.clone();
        let state = &self.host.state;
        let empty = BTreeMap::new();
        let parts = self.parts_seen.as_ref().unwrap_or(&empty);
        let level = result_rig::project_with_parts(&next, &self.context, self.language, parts)?;
        let weave = weave::with_unfolded(&level, &state.unfolded);
        let startup = deck_spores::startup::read_only(&level);
        let drawn = weave::graph_with_language(&weave, &state.opened_ports, self.language, &startup);
        let position = view::vacant_position(&drawn, state, &format!("stored:{id}"))
            .ok_or("The new spore could not be placed.")?;
        next.rig.spore_canvas.get_mut(&self.context).expect("the stored level").placed.insert(id, position);
        Ok(next)
    }

    pub fn release(&mut self, cursor: (f32, f32), bundle: &Bundle, edit: bool) -> (bool, Option<Result<Bundle, String>>) {
        self.release_with_library(cursor, bundle, edit, &[])
    }

    /// The button let go with the Library items the host holds.
    pub fn release_with_library(&mut self, cursor: (f32, f32), bundle: &Bundle, edit: bool, library: &[deck_spores::registry::LibraryItem]) -> (bool, Option<Result<Bundle, String>>) {
        let took = self.at(cursor) || self.host.hand.hand().is_some();
        let (_, gesture) = self.host.state.handle_weave(Event::Release, self.host.drawn.as_ref().map(|drawn| &drawn.weave));
        let gesture = self.pending.take().or(gesture);
        let face = self.face_change.take();
        let pointer_edit = self.result_pointer.release(cursor);
        let result_edit = self.result_edit.take().or(pointer_edit);
        let preview = self.preview.take();
        let borders = std::mem::take(&mut self.border_preview);
        let drag = self.inside_drag.take();
        self.host.state.moving_inside = None;
        if !edit || !self.at(cursor) {
            self.host.hand.cancel();
            return (took, None);
        }
        if (face.is_some() || matches!(gesture, Some(Gesture::Set { .. } | Gesture::Group(_)))) && self.basis.as_ref() != Some(bundle) {
            return (true, Some(Err("The rig changed while the edit was held.".into())));
        }
        if let Some(drag) = drag {
            let change = inside_at(&drag, cursor).and_then(|(id, point)| self.member(&id).map(|(group, member)| {
                if self.basis.as_ref() != Some(bundle) {
                    return Err("The rig changed while the card was held.".into());
                }
                bundle.move_spore_in_group(&self.context, group, member, point)
            }));
            return (true, change);
        }
        if let Some(command) = result_edit {
            let change = self.apply_result(bundle, self.revision, command);
            return (true, (!change.as_ref().is_ok_and(|next| next == bundle)).then_some(change));
        }
        if let Some((spore, face)) = face {
            return (true, Some(bundle.set_spore_face(&self.context, &spore, face)));
        }
        if let Some(gesture) = gesture {
            let next = match gesture {
                Gesture::Set { spore, item, value } => bundle.set_spore_control(&self.context, &spore, &item, value),
                Gesture::Group(spores) => {
                    if let Some(command) = self.host.drawn.as_ref().and_then(|drawn| result_edit::group_command(&drawn.weave, &spores)) {
                        self.apply_result(bundle, self.revision, command)
                    } else {
                        bundle.group_spores(&self.context, &spores)
                    }
                }
                Gesture::Refused(_) => Err(menu::refused_text(matches!(self.language, Language::German)).into()),
                _ => return (took, None),
            };
            return (true, Some(next));
        }
        let change = (|| {
            self.host.hand.hand()?;
            let drawn = self.host.drawn.as_ref()?;
            let over_face = self.face_hits.iter().any(|(rect, _)| rect.has(cursor.0, cursor.1));
            let border = (!over_face).then(|| self.host.hits.iter().rev()
                .find(|(rect, _)| rect.has(cursor.0, cursor.1)).map(|(_, hit)| *hit)).flatten();
            if let Some(Hit::Stub(index)) = border {
                let mut from = self.host.hand.finish_outlet(drawn, &self.host.state.opened_ports, cursor)?;
                let stub = drawn.weave.stubs.get(index)?;
                let (group, member) = self.member(&from.spore)?;
                let group = group.to_owned();
                from.spore = member.into();
                if self.basis.as_ref() != Some(bundle) {
                    return Some(Err("The rig changed while the wire was held.".into()));
                }
                let allowed = borders.get(&stub.thread).cloned().unwrap_or_else(||
                    Err("Use an outgoing border port with an editable receiver in this rig.".into()));
                return Some(allowed.and_then(|()|
                    bundle.connect_group_outlet(&self.context, &group, &from, &stub.thread, self.language)));
            }
            self.host.moved(cursor);
            let language = self.language;
            let drop = self.host.finish_wire_with(over_face.then_some(DropTarget::Elsewhere), language, |from, to, lifted| {
                preview.as_ref().ok_or_else(|| WireRefusal::MissingPort.sentence(language))?
                    .check(from, to, lifted, language)
            })?;
            if self.basis.as_ref() != Some(bundle) {
                return Some(Err("The rig changed while the wire was held.".into()));
            }
            let intent = match drop {
                LetGo::Edit(intent) => intent,
                LetGo::Add { from, at } => {
                    if self.member(&from.spore).is_some() {
                        return Some(Err(menu::refused_text(matches!(self.language, Language::German)).into()));
                    }
                    return self.offer_add(at, Some(&from), bundle, library).err().map(Err);
                }
                LetGo::Refused(why) => return Some(Err(why)),
            };
            let drawn = self.host.drawn.as_ref()?;
            let thread = |id: &str| drawn.weave.threads.iter().find(|thread| thread.id == id).ok_or_else(|| "The cable is no longer projected.".to_string());
            Some(match intent {
                WireIntent::Connect { from, to } => bundle.connect_spore_wire(&self.context, &from, &to),
                WireIntent::Cut { thread: id } if self.touches_inside(&id) =>
                    Err(menu::refused_text(matches!(self.language, Language::German)).into()),
                WireIntent::Cut { thread: id } => thread(&id).and_then(|thread| bundle.cut_spore_wire(&self.context, thread)),
                WireIntent::Reconnect { thread: id, to } => thread(&id).and_then(|thread| bundle.reconnect_spore_wire(&self.context, thread, &to)),
            })
        })();
        (took, change)
    }
}

fn authored_face(spore: &protocol::spore_network::Spore) -> AuthoredFaces {
    if let Some(face) = &spore.faces {
        return AuthoredFaces { spore: face.spore.clone(), inspector: face.inspector.clone(), body: face.body.clone() };
    }
    AuthoredFaces { spore: None, inspector: None, body: Vec::new() }
}

fn default_face_rows(spore: &protocol::spore_network::Spore) -> Vec<FaceEntry> {
    spore.interface.iter().flat_map(|interface| &interface.items).map(|item| FaceEntry {
        item: item.id.clone(), port: true, control: weave::default_control(item), anchor: None,
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_drag_and_menu_expire_when_an_authored_group_unfolds() {
        use deck_spores::results::{Artifact, Results, RunSpec, Take, pick::PickSpore};

        let base: Bundle = serde_json::from_str(include_str!("../../../server/tests/fixtures/rigs/unfolded-outlet.json")).unwrap();
        let mut bundle = base.group_spores("voices", &["first".into(), "second".into()]).unwrap();
        for context in ["voices", "group:group-1"] {
            let level = bundle.spores(context).unwrap().context;
            let mut results = Results::new(format!("rig:{}/{level}", bundle.rig.subject));
            let started = results.restart(Some(RunSpec {
                canvas: "generator:proof".into(), version: 1, from: 6, producer: "fixture".into(),
                near: Point { x: 8.0, y: 7.0 },
            })).started.unwrap();
            results.finish(&started, vec![Take::Passed(Artifact { work: "private/proof.mp4".into(), preview: None })], &PickSpore::default());
            bundle.rig.spore_results.insert(level, serde_json::to_string(&results).unwrap());
        }
        let mut panel = RigSpores { context: "voices".into(), ..RigSpores::default() };
        let draw = |panel: &mut RigSpores| panel.draw(
            &mut DrawList::new(0.6), &Tokens::default(), &bundle, &std::collections::BTreeMap::new(),
            Frame { area: Rect { x: 0., y: 0., w: 960., h: 720. }, cursor: (-1., -1.), secs: 0. },
        );
        draw(&mut panel);
        let at = panel.result_point("result.1").unwrap();
        assert!(panel.context(at, &bundle, true));
        let (old_revision, (_, rows)) = panel.take_result_menu().unwrap();
        let command = rows.into_iter().find(|(row, _)| row.id == "result_group").unwrap().1;
        assert!(panel.press(at, false, false, true));
        let to = (at.0 + 24., at.1);
        assert!(panel.pointer(to));
        assert!(panel.result_pointer.preview(to).is_some());
        panel.card_action(&bundle, old_revision, "group-1", Action::Unfold).unwrap();
        assert!(panel.apply_result(&bundle, old_revision, command).is_err());
        assert!(panel.result_pointer.preview(to).is_none());
        assert!(panel.take_release(true));
        assert!(panel.release(to, &bundle, true).1.is_none());
        draw(&mut panel);
        let inner = panel.card_point("group-1/result.1").unwrap();
        assert!(panel.context(inner, &bundle, true));
        assert!(panel.take_result_menu().is_none());
        let fold = panel.take_card_menu().unwrap();
        assert!(fold.lines.iter().any(|line| line.enabled && line.action == Action::Fold));
        panel.card_action(&bundle, fold.revision, &fold.spore, Action::Fold).unwrap();
        assert!(panel.host.state.unfolded.is_empty());
    }

    #[test]
    fn localized_spores_buses_and_warning_follow_the_editor_projection() {
        use protocol::spore_network::Severity;

        let bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let tokens = Tokens::default();
        let area = Rect { x: 0., y: 0., w: 1440., h: 960. };
        for (language, scene, rig, warning) in [
            (Language::English, "↑ scene · 2 ch", "↑ rig · 2 ch", "The incoming audio bus is unknown."),
            (Language::German, "↑ Szene · 2 Kan.", "↑ Rig · 2 Kan.", "Der eingehende Audiobus ist unbekannt."),
        ] {
            let draw_at = |context: &str| {
                let mut panel = RigSpores { context: context.into(), ..RigSpores::with_language(language) };
                let mut draw = DrawList::new(0.6);
                panel.draw(&mut draw, &tokens, &bundle, &std::collections::BTreeMap::new(), Frame { area, cursor: (-1., -1.), secs: 0. });
                (panel.host.drawn.unwrap().weave, draw)
            };
            for (context, label) in [("", scene), ("mix1", rig)] {
                let (_, draw) = draw_at(context);
                assert!(draw.texts().contains(&label), "{:?}", draw.texts());
            }

            let (weave, _) = draw_at("fft");
            let stub = weave.stubs.iter().find(|stub| stub.side == Direction::In && stub.signal == Signal::Audio).unwrap();
            assert!(weave.problems.iter().any(|problem|
                problem.at == stub.thread && problem.severity == Severity::Warning && problem.text == warning));
        }
    }

    #[test]
    fn native_unfolded_group_wires_and_moves_in_the_rig_draft() {
        let base: Bundle = serde_json::from_str(include_str!("../../../server/tests/fixtures/rigs/unfolded-outlet.json")).unwrap();
        let base = base.group_spores("voices", &["first".into(), "second".into()]).unwrap();
        let mut panel = RigSpores { context: "voices".into(), ..RigSpores::default() };
        let draw = |panel: &mut RigSpores, bundle: &Bundle| panel.draw(
            &mut DrawList::new(0.6), &Tokens::default(), bundle, &std::collections::BTreeMap::new(),
            Frame { area: Rect { x: 0., y: 0., w: 400., h: 340. }, cursor: (-1., -1.), secs: 0. },
        );
        let menu = |panel: &mut RigSpores, bundle: &Bundle, id: &str, action| {
            assert!(panel.context(panel.card_point(id).unwrap(), bundle, true));
            let menu = panel.take_card_menu().unwrap();
            assert!(menu.lines.iter().any(|line| line.enabled && line.action == action));
            panel.card_action(bundle, menu.revision, &menu.spore, action).unwrap();
        };
        draw(&mut panel, &base);
        menu(&mut panel, &base, "group-1", Action::Unfold);
        draw(&mut panel, &base);
        assert!(panel.card_point("group-1").is_none());
        let release_on_border = |panel: &mut RigSpores, bundle: &Bundle, to| {
            let from = panel.pin_point("group-1/second.out", true).unwrap();
            assert!(panel.press(from, false, false, true));
            assert!(panel.pointer(to));
            assert!(panel.take_release(true));
            panel.release(to, bundle, true).1.unwrap()
        };
        let compiled = panel.host.drawn.as_ref().unwrap().weave.stubs.iter().enumerate()
            .find(|(_, stub)| !panel.level.as_ref().unwrap().threads.iter().any(|wire| wire.id == stub.thread)).unwrap().0;
        let to = panel.hit_point(Hit::Stub(compiled)).unwrap();
        assert!(release_on_border(&mut panel, &base, to).unwrap_err().contains("editable receiver"));
        let to = panel.border_point("/route/0").unwrap();
        let wired = release_on_border(&mut panel, &base, to).unwrap();
        assert_eq!(wired.rig.routes.len(), base.rig.routes.len() + 1);
        assert_eq!(wired.instruments, base.instruments);
        assert_eq!(&wired.rig.routes[..2], &base.rig.routes);
        assert_eq!(wired.rig.routes[2].from, "voices:second.out");
        assert_eq!(wired.rig.routes[2].to, "mix:mix.in1");

        draw(&mut panel, &wired);
        assert!(panel.card_point("group-1/second").is_some(), "unfold survives a saved edit");
        let to = panel.border_point("/route/0").unwrap();
        assert!(release_on_border(&mut panel, &wired, to).unwrap_err().contains("already exists"));
        let from = panel.card_point("group-1/second").unwrap();
        assert!(panel.press(from, false, false, true));
        assert!(panel.face_spore().is_none());
        let to = (from.0, from.1 + 26.);
        assert!(panel.pointer(to));
        assert!(panel.take_release(true));
        let moved = panel.release(to, &wired, true).1.unwrap().unwrap();
        assert_eq!(moved.rig.routes, wired.rig.routes);
        assert!(moved.rig.spore_groups[0].placed["second"].y > 0.0);

        let copy = crate::wires::difference(&base, &moved);
        let reopened = crate::wires::over(&copy, &base);
        assert_eq!(reopened, moved);
        let mut panel = RigSpores { context: "voices".into(), ..RigSpores::default() };
        draw(&mut panel, &reopened);
        let same_home = |panel: &RigSpores, id| {
            let edge = panel.host.drawn.as_ref().unwrap().weave.threads.iter()
                .find(|thread| thread.home.as_ref().is_some_and(|home| home.path == "/route/2")).unwrap();
            assert_eq!(edge.from.spore, id);
            assert_eq!(edge.home.as_ref().unwrap().doc, "rig:character.unfolded-test");
        };
        same_home(&panel, "group-1");
        menu(&mut panel, &reopened, "group-1", Action::Unfold);
        draw(&mut panel, &reopened);
        same_home(&panel, "group-1/second");
        assert_eq!(panel.host.state.inside_positions["group-1/second"], moved.rig.spore_groups[0].placed["second"]);
        menu(&mut panel, &reopened, "group-1/second", Action::Fold);
        draw(&mut panel, &reopened);
        same_home(&panel, "group-1");
    }

    #[test]
    fn only_a_left_press_in_spores_owns_its_release() {
        let mut panel = RigSpores { area: Some(Rect { x: 0., y: 0., w: 100., h: 100. }), ..Default::default() };
        assert!(!panel.press((120., 30.), false, false, true));
        assert!(!panel.pointer((20., 30.)));
        assert!(!panel.take_release(true));
        assert!(panel.press((20., 30.), false, false, true));
        assert!(!panel.take_release(false));
        assert!(panel.pointer((120., 30.)));
        assert!(panel.take_release(true));
        assert!(!panel.take_release(true));
    }

    /// The rig host takes the same landing as the stored canvases, then hands the kind and join to the
    /// rig driver's compiled part.
    #[test]
    fn a_rig_add_lands_through_the_shared_entry_before_compiling() {
        let bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let mut panel = RigSpores { context: "voice".into(), ..RigSpores::default() };
        panel.draw(
            &mut DrawList::new(0.6), &Tokens::default(), &bundle, &std::collections::BTreeMap::new(),
            Frame { area: Rect { x: 0., y: 0., w: 960., h: 720. }, cursor: (-1., -1.), secs: 0. },
        );
        panel.offer_add((12., 10.), None, &bundle, &[]).unwrap();
        let deck_spores::add::Offer { near, list, .. } = panel.add.as_ref().expect("the add menu opens");
        let row = list.rows.iter().find(|row| row.addition.spore_kind == "event:hand").expect("By hand is a row");
        let hands = |bundle: &Bundle| bundle.instruments.iter().flat_map(|instrument| &instrument.nodes)
            .filter(|node| node.kind == "world" && node.params.get("source").and_then(toml::Value::as_str) == Some("hand"))
            .count();
        let before = hands(&bundle);
        let next = panel.apply_add(&bundle, panel.revision, &row.candidate, near.clone(), &row.addition).unwrap();
        assert_eq!(hands(&next), before + 1, "the compiled rig gained one hand world node");
    }

    #[test]
    fn a_library_source_and_condition_reload_as_dormant_rig_spores() {
        let bundle = Bundle::core("character.catpope").unwrap().unwrap();
        let mut panel = RigSpores { toon: Some("catpope".into()), ..RigSpores::default() };
        let draw = |panel: &mut RigSpores, bundle: &Bundle| panel.draw(
            &mut DrawList::new(0.6), &Tokens::default(), bundle, &BTreeMap::new(),
            Frame { area: Rect { x: 0., y: 0., w: 960., h: 720. }, cursor: (-1., -1.), secs: 0. },
        );
        draw(&mut panel, &bundle);
        let library = [deck_spores::registry::LibraryItem { toon: "catpope".into(), item: "scene:nave".into(), label: "Feilchen Library".into() }];
        let mut next = bundle.clone();
        let point = panel.host.place_of("voice").expect("the voice group is drawn");
        for kind in ["library:catpope/scene:nave", "condition"] {
            panel.offer_add((12., 10.), None, &next, &library).unwrap();
            let (revision, offer) = panel.take_add_menu().unwrap();
            let row = offer.list.rows.iter().find(|row| row.addition.spore_kind == kind).unwrap();
            assert!(row.addable(), "{}", row.shown_detail());
            assert_eq!(row.chip.as_deref(), Some("not running here"));
            next = panel.apply_add(&next, revision, &row.candidate, point.clone(), &row.addition).unwrap();
            draw(&mut panel, &next);
            if kind.starts_with("library:") {
                if let Some(path) = std::env::var_os("SCUTOONS_RIG_CANVAS_FIXTURE") {
                    crate::wires::save_draft(std::path::Path::new(&path), &bundle, &next, None).unwrap();
                }
            }
        }
        assert_eq!(bundle.instruments, next.instruments);
        let path = std::env::temp_dir().join(format!("scutoons-rig-canvas-{}.toml", std::process::id()));
        crate::wires::save_draft(&path, &bundle, &next, Some(41)).unwrap();
        let reloaded = crate::wires::load_draft(&path, &bundle);
        std::fs::remove_file(path).unwrap();
        assert_eq!(reloaded.rig, next.rig);
        let json = serde_json::to_string(&next.rig).unwrap();
        assert_eq!(serde_json::from_str::<deck_space::rig::Rig>(&json).unwrap(), next.rig);

        panel.basis = None;
        draw(&mut panel, &reloaded);
        let drawn = panel.host.drawn.as_ref().unwrap();
        let source = drawn.weave.spores.iter().find(|spore| spore.address == "library:catpope/scene:nave").unwrap();
        let condition = drawn.weave.spores.iter().find(|spore| spore.kind == "condition").unwrap();
        for spore in [source, condition] {
            let node = drawn.graph.node(&spore.id).unwrap();
            assert_eq!(drawn.graph.nodes[node].detail, "not running here");
            let saved = &drawn.weave.canvas.as_ref().unwrap().placed.as_ref().unwrap()[&spore.id];
            assert_ne!(saved, &point, "an occupied landing must move");
            let cards = &panel.host.state.drawn;
            let rect = cards.iter().find(|(id, _)| id == &spore.id).unwrap().1;
            for (id, other) in cards.iter().filter(|(id, _)| id != &spore.id) {
                assert!(rect.x >= other.x + other.w || other.x >= rect.x + rect.w
                    || rect.y >= other.y + other.h || other.y >= rect.y + rect.h, "{} overlaps {id}", spore.id);
            }
            assert!(weave::event_outlet(spore).is_none());
            assert!(!reloaded.spores("voice").unwrap().spores.iter().any(|nested| nested.id == spore.id));
        }
    }

    /// #1226 U9: the canvas shows each rig the open rig carries as one card at the spot it hangs at – named after the
    /// part, the spot in its detail – with the carrier's route into it as a cable to that card; the part's own tracks are
    /// no boxes of this canvas, and the part's own nodes are not loose cards here.
    #[test]
    fn the_canvas_shows_the_carrier_s_parts_and_the_route_into_one() {
        use deck_space::rig::body::{Attached, Body};
        use deck_space::rig::Route;
        let mut carrier = Bundle::empty("item.carrier");
        carrier.rig.body = Some(Body { model: "characters/catpope/coat.glb".into(), height: None, pores: Vec::new() });
        carrier.rig.attached = vec![Attached { rig: "rig:item.part".into(), spot: "top".into() }];
        carrier.rig.routes = vec![Route { from: "clock:beat".into(), to: "spot:top/voice:voice.freq".into(), scale: 1.0, offset: 0.0 }];
        let part = Bundle::core("character.catpope").unwrap().unwrap();
        let parts = std::collections::BTreeMap::from([("item.part".to_string(), part)]);

        let mut panel = RigSpores::default();
        let mut draw = DrawList::new(0.6);
        panel.draw(&mut draw, &Tokens::default(), &carrier, &parts, Frame { area: Rect { x: 0., y: 0., w: 1280., h: 720. }, cursor: (-1., -1.), secs: 0. });

        let weave = &panel.host.drawn.as_ref().unwrap().weave;
        let card = weave.spores.iter().find(|spore| spore.id == "part:top").expect("the part's card");
        assert_eq!((card.kind.as_str(), card.label.as_str(), card.family), ("part", "part", protocol::spore_network::Family::Container));
        assert_eq!(card.detail.as_deref(), Some("hangs at top"));
        assert!(weave.spores.iter().any(|spore| spore.id == "tempo"), "the carrier's clock is a spore of this canvas");
        assert!(!weave.spores.iter().any(|spore| spore.id.starts_with("top_")), "the part's nodes are inside its card, not loose: {:?}", weave.spores.iter().map(|s| &s.id).collect::<Vec<_>>());
        assert!(!weave.spores.iter().any(|spore| spore.kind == "track" && matches!(spore.id.as_str(), "drone" | "voice")), "the part's tracks are no boxes here");
        let route = weave.threads.iter().find(|thread| thread.to.spore == "part:top").expect("the route into the part");
        assert_eq!(route.to.port, "voice_voice.freq");
        assert_eq!(route.signal, protocol::spore_network::Signal::Control);
        assert!(route.home.as_ref().is_some_and(|home| home.doc == "rig:item.carrier" && home.path == "/route/0"));
        assert!(panel.card_point("part:top").is_some(), "the card is a hit on the canvas");
    }
}
