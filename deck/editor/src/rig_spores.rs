use deck_kit::base::{draw::DrawList, tokens::Tokens};
use deck_kit::editor::controls::Rect;
use deck_space::rig::Bundle;
use deck_spores::{
    Hit, State,
    hand::{DropTarget, Hand, WireDrag, WireDrop, WireIntent, WirePreview},
    input::{Event, Gesture},
    menu::{self, AddRow},
    view,
    weave::{self, Drawn},
};
use protocol::spore_checks::{SporeAddition, WireRefusal};
use protocol::spore_network::{Control, Direction, End, FaceEntry, Signal};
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

#[derive(Default)]
pub struct RigSpores {
    language: Language,
    state: State,
    basis: Option<Bundle>,
    drawn: Option<Drawn>,
    context: String,
    area: Option<Rect>,
    hits: Vec<(Rect, Hit)>,
    hand: WireDrag,
    preview: Option<WirePreview>,
    revision: u64,
    add: Option<((f32, f32), Vec<AddRow>)>,
    left_pressed: bool,
    last_press: Option<(Hit, std::time::Instant)>,
    pending: Option<Gesture>,
    pub body_target: Option<(String, String, String)>,
    face_open: bool,
    face_inspector: bool,
    face_scroll: usize,
    face_hits: Vec<(Rect, FacePress)>,
    face_change: Option<(String, Option<AuthoredFaces>)>,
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
        let graph = &self.drawn.as_ref()?.graph;
        let i = graph.nodes.iter().position(|n| n.id == node)?;
        let pins = if out {
            &graph.nodes[i].outs
        } else {
            &graph.nodes[i].ins
        };
        let k = pins.iter().position(|p| p.label == label)?;
        let (_, r) = self.state.pins.iter().find(|(at, _)| *at == (i, out, k))?;
        Some((r.x + r.w / 2., r.y + r.h / 2.))
    }

    pub(crate) fn control_point(&self, spore: &str, item: &str) -> Option<(f32, f32)> {
        let drawn = self.drawn.as_ref()?;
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
            .hits
            .iter()
            .find(|(_, hit)| matches!(hit, Hit::Control(n, i, _) if *n == node && *i == slot))?;
        Some((rect.x + rect.w * 0.5, rect.y + rect.h * 0.5))
    }

    pub(crate) fn wire_point(&self, from: &str, to: &str) -> Option<(f32, f32)> {
        let drawn = self.drawn.as_ref()?;
        let edge = drawn.graph.links.iter().position(|wire| {
            let a = &drawn.graph.nodes[wire.from.0];
            let b = &drawn.graph.nodes[wire.to.0];
            format!("{}.{}", a.id, a.outs[wire.from.1].label) == from
                && format!("{}.{}", b.id, b.ins[wire.to.1].label) == to
        })?;
        let (_, wire) = self.state.wires.iter().find(|(index, _)| *index == edge)?;
        let points = wire.points();
        points.get(points.len() / 2).copied()
    }

    pub(crate) fn blank_point(&self, away: (f32, f32)) -> Option<(f32, f32)> {
        let canvas = self.state.canvas;
        let lifted = self.hand.hand().and_then(|hand| hand.lifted);
        (1..8).flat_map(|x| (1..8).map(move |y| (canvas.x + canvas.w * x as f32 / 8., canvas.y + canvas.h * y as f32 / 8.)))
            .find(|at| (at.0 - away.0).hypot(at.1 - away.1) >= deck_spores::pick::DRAG
                && !self.face_hits.iter().any(|(rect, _)| rect.has(at.0, at.1))
                && DropTarget::at(&self.hits, &self.state.wires, *at, lifted) == DropTarget::Blank)
    }

    pub(crate) fn frame_pins(&mut self, from: &str, to: &str) {
        if let (Some(a), Some(b)) = (self.pin_point(from, true), self.pin_point(to, false)) {
            let canvas = self.state.canvas;
            let center = ((a.0 + b.0) / 2. - canvas.x, (a.1 + b.1) / 2. - canvas.y);
            let ratio = (canvas.w * 0.55 / (a.0 - b.0).abs().max(1.))
                .min(canvas.h * 0.48 / (a.1 - b.1).abs().max(1.));
            self.state
                .view
                .zoom_to(center, (self.state.view.zoom * ratio).min(1.2));
            self.state
                .view
                .pan_by((canvas.w / 2. - center.0, canvas.h / 2. - center.1));
            self.state.touched = true;
        }
    }

    fn refresh_ports(&mut self) {
        if let Some(drawn) = &mut self.drawn {
            *drawn = weave::graph_with_language(&drawn.weave, &self.state.opened_ports, self.language);
        }
    }

    pub(crate) fn navigate(&mut self, address: &str) {
        let Some(drawn) = &self.drawn else { return };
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
        self.state = State::default();
        self.hand.cancel();
        self.preview = None;
        self.add = None;
        self.revision = self.revision.wrapping_add(1);
        self.basis = None;
    }

    pub fn draw(&mut self, d: &mut DrawList, t: &Tokens, bundle: &Bundle, area: Rect, cursor: (f32, f32), secs: f32) {
        if self.basis.as_ref() != Some(bundle) {
            if self.basis.as_ref().is_some_and(|old| old.rig.subject != bundle.rig.subject) {
                self.state = State::default();
                self.context.clear();
                self.face_open = false;
            }
            self.hand.cancel();
            self.preview = None;
            self.add = None;
            self.revision = self.revision.wrapping_add(1);
            self.body_target = None;
            self.pending = None;
            self.face_change = None;
            self.basis = Some(bundle.clone());
            self.drawn = bundle.spores_with_language(&self.context, self.language).or_else(|_| {
                self.context.clear();
                bundle.spores_with_language("", self.language)
            }).ok().map(|w| weave::graph_with_language(&w, &self.state.opened_ports, self.language));
        }
        self.area = Some(area);
        self.hits.clear();
        self.face_hits.clear();
        let Some(drawn) = &self.drawn else { return };
        let head = Rect { h: t.size.row.min(area.h), ..area };
        let canvas = Rect { y: area.y + head.h, h: (area.h - head.h).max(0.0), ..area };
        let empty = protocol::spore_network::Canvas::default();
        let doc = drawn.weave.canvas.as_ref().unwrap_or(&empty);
        self.state.secs = secs;
        d.clip(Some(area));
        self.hits = view::head(d, t, &self.state, (&drawn.graph, &drawn.weave.levels), head, cursor);
        let laid = view::lay(t, &mut self.state, (&drawn.graph, &drawn.frames, doc, Some(&drawn.weave)), cursor, canvas);
        let lent = view::Lent {
            weave: Some(&drawn.weave), german: matches!(self.language, Language::German), flow: Some(secs),
            lifted: self.hand.hand().and_then(|hand| hand.lifted), marked: &[], editing: &|_| None,
        };
        self.hits.extend(view::paint(d, t, &mut self.state, (&drawn.graph, &laid, doc), lent, cursor));
        if let Some(hand) = self.hand.hand() {
            view::paint_hand(d, t, &laid.cam, &self.state, hand, self.preview.as_ref(), cursor);
        }
        d.clip(None);
        self.draw_face(d, t, area);
    }

    fn face_spore(&self) -> Option<&protocol::spore_network::Spore> {
        self.drawn.as_ref()?.weave.spores.iter().find(|spore| self.state.focus.as_ref() == Some(&spore.id) && spore.interface.is_some())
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
        self.left_pressed = true;
        if let Some((_, action)) = self.face_hits.iter().rev().find(|(rect, _)| rect.has(cursor.0, cursor.1)) {
            if edit { self.choose_face(action.clone()); }
            return true;
        }
        let Some(drawn) = &self.drawn else { return true };
        let hit = self.hits.iter().rev().find(|(r, _)| r.has(cursor.0, cursor.1)).map(|(_, hit)| *hit).unwrap_or(Hit::Canvas);
        if edit && alt {
            if let Hit::Control(node, item, _) = hit {
                self.body_target = drawn.graph.nodes.get(node)
                    .and_then(|node| drawn.weave.spores.iter().find(|spore| spore.id == node.id))
                    .and_then(|spore| Some((self.context.clone(), spore.id.clone(), spore.interface.as_ref()?.items.get(item)?.id.clone())));
                return true;
            }
        }
        if edit && self.hand.press_wire(&drawn.graph, &self.state.wires, Some(hit), shift, cursor) {
            self.preview = self.wire_preview();
            return true;
        }
        let now = std::time::Instant::now();
        let double = self.last_press.take().is_some_and(|(prior, at)| prior == hit && now.duration_since(at).as_millis() <= 350);
        let event = if double && matches!(hit, Hit::Node(_)) {
            Event::DoublePress { hit }
        } else {
            self.last_press = Some((hit, now));
            Event::Press { hit, at: cursor }
        };
        self.state.handle(Event::Shift(shift));
        let (_, gesture) = self.state.handle_weave(event, Some(&drawn.weave));
        match gesture {
            Some(Gesture::Enter(address) | Gesture::Level(address)) => self.navigate(&address),
            Some(Gesture::TakePin(pin)) if edit => {
                self.hand.start(Hand::take(&drawn.graph, pin), cursor);
                self.preview = self.wire_preview();
            }
            Some(gesture @ (Gesture::Set { .. } | Gesture::Group(_))) if edit => self.pending = Some(gesture),
            _ => {}
        }
        if matches!(hit, Hit::HiddenPorts(_)) {
            self.refresh_ports();
        }
        true
    }

    pub fn pointer(&mut self, cursor: (f32, f32)) -> bool {
        if !self.left_pressed { return false; }
        let (_, gesture) = self.state.handle(Event::Drag { at: cursor });
        if let Some(gesture @ Gesture::Set { .. }) = gesture { self.pending = Some(gesture); }
        true
    }

    pub fn escape(&mut self) -> bool {
        let control = self.state.cancel_control_drag();
        if self.body_target.take().is_some() { return true; }
        if self.face_change.take().is_some() { return true; }
        if self.pending.take().is_some() { return true; }
        if !self.hand.key(deck_spores::input::Key::Escape) && !control { return false; }
        self.preview = None;
        self.state.handle(Event::Release);
        true
    }

    pub fn wheel(&mut self, cursor: (f32, f32), delta: (f32, f32), fingers: bool, pinch: bool) -> bool {
        if !self.at(cursor) { return false; }
        if self.face_open && self.face_hits.iter().any(|(rect, _)| rect.has(cursor.0, cursor.1)) {
            self.face_scroll = if delta.1 < 0.0 { self.face_scroll.saturating_add(1) } else { self.face_scroll.saturating_sub(1) };
            return true;
        }
        self.state.handle(Event::Wheel { at: cursor, delta, fingers, pinch });
        true
    }

    pub fn take_release(&mut self, left: bool) -> bool {
        left && std::mem::take(&mut self.left_pressed)
    }

    fn wire_preview(&self) -> Option<WirePreview> {
        let drawn = self.drawn.as_ref()?;
        let targets = self.hand.hand()?.targets(drawn, &self.state.opened_ports)?;
        let checks = self.basis.as_ref()?.spore_wire_checks(&self.context).ok()?;
        let reasons = targets.ends().map(|to| {
            checks.check(&targets.from, to, targets.lifted.as_deref(), self.language).err()
        }).collect();
        targets.preview(reasons)
    }

    fn offer_add(&mut self, at: (f32, f32), from: Option<&End>, bundle: &Bundle) -> Result<(), String> {
        let Some(drawn) = &self.drawn else { return Ok(()) };
        let candidates = bundle.spore_wire_checks(&self.context)?.candidates();
        let rows = menu::add_rows(&drawn.weave, from, &candidates).map_err(|why| why.sentence(self.language))?;
        if rows.is_empty() {
            if from.is_some() {
                return Err(menu::no_fit(matches!(self.language, Language::German)).into());
            }
        } else {
            self.add = Some((at, rows));
        }
        Ok(())
    }

    pub fn context(&mut self, at: (f32, f32), bundle: &Bundle, edit: bool) -> bool {
        if !self.at(at) { return false; }
        if edit && self.basis.as_ref() == Some(bundle) && self.hand.hand().is_none()
            && !self.face_hits.iter().any(|(rect, _)| rect.has(at.0, at.1))
            && DropTarget::at(&self.hits, &self.state.wires, at, None) == DropTarget::Blank
        {
            // Opening an empty menu in a level without an insertion provider has no effect.
            let _ = self.offer_add(at, None, bundle);
        }
        true
    }

    pub fn take_add_menu(&mut self) -> Option<(u64, (f32, f32), Vec<AddRow>)> {
        let (at, rows) = self.add.take()?;
        Some((self.revision, at, rows))
    }

    pub fn apply_add(&self, bundle: &Bundle, revision: u64, addition: &SporeAddition) -> Result<Bundle, String> {
        if self.revision != revision || self.area.is_none() || self.basis.as_ref() != Some(bundle) {
            return Err("The rig changed while the menu was open.".into());
        }
        bundle.add_spore(&self.context, addition)
    }

    pub fn release(&mut self, cursor: (f32, f32), bundle: &Bundle, edit: bool) -> (bool, Option<Result<Bundle, String>>) {
        let took = self.at(cursor) || self.hand.hand().is_some();
        let (_, gesture) = self.state.handle_weave(Event::Release, self.drawn.as_ref().map(|drawn| &drawn.weave));
        let gesture = self.pending.take().or(gesture);
        let face = self.face_change.take();
        let preview = self.preview.take();
        if !edit || !self.at(cursor) {
            self.hand.cancel();
            return (took, None);
        }
        if let Some((spore, face)) = face {
            return (true, Some(bundle.set_spore_face(&self.context, &spore, face)));
        }
        if let Some(gesture) = gesture {
            let next = match gesture {
                Gesture::Set { spore, item, value } => bundle.set_spore_control(&self.context, &spore, &item, value),
                Gesture::Group(spores) => bundle.group_spores(&self.context, &spores),
                _ => return (took, None),
            };
            return (true, Some(next));
        }
        let change = (|| {
            let lifted = self.hand.hand()?.lifted;
            let target = if self.face_hits.iter().any(|(rect, _)| rect.has(cursor.0, cursor.1)) {
                DropTarget::Elsewhere
            } else {
                DropTarget::at(&self.hits, &self.state.wires, cursor, lifted)
            };
            let drop = self.hand.finish_checked(self.drawn.as_ref()?, &self.state.opened_ports, target, cursor,
                self.language, |from, to, lifted| {
                    preview.as_ref().ok_or_else(|| WireRefusal::MissingPort.sentence(self.language))?
                        .check(from, to, lifted, self.language)
                })?;
            if self.basis.as_ref() != Some(bundle) {
                return Some(Err("The rig changed while the wire was held.".into()));
            }
            let intent = match drop {
                WireDrop::Edit(intent) => intent,
                WireDrop::Add { from, at } => return self.offer_add(at, Some(&from), bundle).err().map(Err),
                WireDrop::Refused(why) => return Some(Err(why)),
            };
            let drawn = self.drawn.as_ref()?;
            let thread = |id: &str| drawn.weave.threads.iter().find(|thread| thread.id == id).ok_or_else(|| "The cable is no longer projected.".to_string());
            Some(match intent {
                WireIntent::Connect { from, to } => bundle.connect_spore_wire(&self.context, &from, &to),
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
                panel.draw(&mut draw, &tokens, &bundle, area, (-1., -1.), 0.);
                (panel.drawn.unwrap().weave, draw)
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
}
