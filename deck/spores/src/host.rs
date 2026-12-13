//! The canvas host (#1209, ONE-CANVAS.md): the per-canvas state every editor that shows a spore canvas needs, once. A host
//! is the widget's `State`, the weave drawn (`Drawn`), the hits of the last frame, the hand of a wire held and the one
//! rem the frame was laid out at, with the entry points that touch them – `draw`, `press`, `release`, `wheel`,
//! `cancel`. What a document does with a touch is the app's: it implements `Canvas` (one edit, "may this change?", a
//! sentence to say) and keeps what only it knows – its menus, its head's words, its results.
use std::collections::HashSet;

use deck_kit::base::draw::{DrawList, Rect};
use deck_kit::base::tokens::Tokens;
use deck_kit::base::wire::Wire;
use protocol::spore_checks;
use protocol::spore_network::{End, Point};
use protocol::spore_text::Language;

use crate::authoring::edit as canvas_edit;
use crate::hand::{self, DropTarget, LetGo};
use crate::input::{Event, Gesture};
use crate::weave::Drawn;
use crate::{view, At, Hit, State};

/// What the app behind a canvas answers: where a change goes, and what may change.
pub trait Canvas {
    /// One edit of the weave, written where the document keeps it; false when it was refused (the app says why).
    fn command(&mut self, command: canvas_edit::Command) -> bool;
    /// The canvas shown changes nowhere (a master opened with no slot): the app says so, here true.
    fn read_only(&mut self) -> bool {
        false
    }
    /// A sentence for the user (a wire the check refused).
    fn say(&mut self, words: String);
    /// A spore the document authors, which a press may take and carry (not a result laid over it).
    fn authored(&self, drawn: &Drawn, id: &str) -> bool;
}

/// What a head says of the canvas beside the host's own controls: the app's words and buttons.
pub trait Head {
    /// the room all of it takes, its right margin included; nothing said takes none
    fn width(&self, d: &DrawList, t: &Tokens) -> f32;
    /// drawn against the right end of `row`
    fn draw(&mut self, d: &mut DrawList, t: &Tokens, row: Rect, cursor: (f32, f32));
}

/// What the let-go of the pointer did to the wire the hand held.
#[derive(Debug, PartialEq)]
pub enum Let {
    /// no wire was in the hand
    Nothing,
    /// the wire ended: whether the app took the press as its own
    Done(bool),
    /// a wire let go on the empty canvas: the add offer, joined to `from`, at the screen place
    Add { from: End, at: (f32, f32) },
}

/// Authored spores carried by the pointer: where the press was and where each carried spore stood (canvas rems) – a
/// placed place or where the layout put it.
pub struct Carry {
    pub from: (f32, f32),
    pub bases: Vec<(String, Point)>,
}

impl Carry {
    /// Where the carry would put the spores were it let go at `at` (px → rems, `scale` px per rem); none below the drag step.
    pub fn moves(&self, at: (f32, f32), scale: f32) -> Option<Vec<(String, Point)>> {
        let (x, y) = (at.0 - self.from.0, at.1 - self.from.1);
        if !x.is_finite() || !y.is_finite() || x.hypot(y) < crate::pick::DRAG || scale <= 0.0 {
            return None;
        }
        let (dx, dy) = (f64::from(x / scale), f64::from(y / scale));
        Some(self.bases.iter().map(|(id, base)| (id.clone(), Point { x: base.x + dx, y: base.y + dy })).collect())
    }
}

/// `id` is a spore the canvas authors, not a use's own results laid over it (those move, group and delete through
/// `result_edit` whatever the use).
pub fn authored(drawn: &Drawn, id: &str) -> bool {
    !id.starts_with("result.")
        && !id.starts_with("result-group.")
        && id != crate::results::edit::PICKER
        && drawn.weave.spores.iter().any(|spore| spore.id == id)
}

/// The canvas-rem place a spore stands: its hand-placed point, else where the layout put it (`rem` pixels per rem).
pub fn place_of(drawn: &Drawn, state: &State, rem: f32, id: &str) -> Option<Point> {
    drawn
        .weave
        .canvas
        .as_ref()
        .and_then(|doc| doc.placed.as_ref())
        .and_then(|placed| placed.get(id))
        .cloned()
        .or_else(|| {
            state.drawn.iter().find(|(known, _)| known == id).map(|(_, rect)| Point {
                x: f64::from(rect.x / rem.max(1.0)),
                y: f64::from(rect.y / rem.max(1.0)),
            })
        })
}

/// The carry a press on spore `id` at `from` starts: the spore, or every selected one when it is one of them, each
/// where it stands; none when `authors` does not own it.
pub fn take(drawn: &Drawn, state: &State, rem: f32, id: String, from: (f32, f32), authors: &dyn Fn(&Drawn, &str) -> bool) -> Option<Carry> {
    if !authors(drawn, &id) {
        return None;
    }
    let ids: Vec<String> = if state.selected.contains(&id) {
        state.selected.iter().filter(|id| authors(drawn, id)).cloned().collect()
    } else {
        vec![id]
    };
    let bases = ids.iter().filter_map(|id| place_of(drawn, state, rem, id).map(|point| (id.clone(), point))).collect();
    Some(Carry { from, bases })
}

/// One spore canvas's state.
#[derive(Default)]
pub struct Host {
    pub state: State,
    pub drawn: Option<Drawn>,
    /// what the last frame drew, the head's controls and the paint, in the order drawn
    pub hits: Vec<(Rect, Hit)>,
    /// one rem in pixels at the last frame
    pub rem: f32,
    pub hand: hand::WireDrag,
    /// authored spores held by the pointer; their ghost is drawn and the let-go is one `Move`
    pub carry: Option<Carry>,
    /// the pointer at the last press, drag or move
    pub last_at: (f32, f32),
    /// the language the cards are painted in
    pub german: bool,
    /// the show clock the wires flow by, where the canvas shows a live rig
    pub flow: Option<f32>,
    /// The wires the app marks (the loops that would close, #1197), by the canvas thread's id: their wire is drawn as
    /// the warning it is. An id of a wire the weave no longer has is left out.
    pub marked: Vec<String>,
}

impl Host {
    /// The weave shown changed: whatever was held is let go. The view stays.
    pub fn let_go(&mut self) {
        self.hits.clear();
        self.hand.cancel();
        self.carry = None;
    }

    /// The hit under a point: the one drawn last.
    pub fn hit_at(&self, (x, y): (f32, f32)) -> Option<Hit> {
        self.hits.iter().rev().find(|(r, _)| r.has(x, y)).map(|(_, hit)| *hit)
    }

    /// Pixels per canvas rem at the view's zoom.
    pub fn scale(&self) -> f32 {
        self.rem * self.state.view.zoom
    }

    /// The canvas-rem place a spore stands: its hand-placed point, else where the layout put it.
    pub fn place_of(&self, id: &str) -> Option<Point> {
        place_of(self.drawn.as_ref()?, &self.state, self.rem, id)
    }

    /// The canvas-rem place under a screen point.
    pub fn world(&self, at: (f32, f32)) -> Point {
        let (x, y) = self.state.view.to_world(self.state.local(at.0, at.1));
        let unit = f64::from(self.rem.max(1.0));
        Point { x: f64::from(x) / unit, y: f64::from(y) / unit }
    }

    /// The add menu at the screen place `at`, over the weave drawn: the one `add::offer`, its `near` the canvas place under
    /// `at`. None while nothing is drawn.
    pub fn offer_add(&self, from: Option<&End>, at: (f32, f32), candidates: &[spore_checks::Candidate], language: Language) -> Option<Result<crate::add::Offer, spore_checks::WireRefusal>> {
        let drawn = self.drawn.as_ref()?;
        Some(crate::add::offer(&drawn.weave, from, candidates, language, at, self.world(at)))
    }

    /// The head (the host's controls and legend, the app's words behind them) and the laid-out, painted canvas in
    /// `area`; `preview` stands in for the weave's own canvas document while a carry or a drag shows its end. Returns the
    /// canvas rect under the head. The wire in the hand is `draw_hand`'s, after what the app paints over the canvas.
    pub fn draw(
        &mut self, d: &mut DrawList, t: &Tokens, area: Rect, cursor: (f32, f32),
        preview: Option<&protocol::spore_network::Canvas>, head_words: &mut dyn Head,
    ) -> Option<Rect> {
        self.draw_over(d, t, area, cursor, preview, head_words, &mut |_, _, _| {})
    }

    /// `draw`, with what the app paints over the laid canvas (inside the canvas clip), given the layout and the host.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_over(
        &mut self, d: &mut DrawList, t: &Tokens, area: Rect, cursor: (f32, f32),
        preview: Option<&protocol::spore_network::Canvas>, head_words: &mut dyn Head,
        over: &mut dyn FnMut(&mut DrawList, &view::Laid<'_>, &Host),
    ) -> Option<Rect> {
        self.rem = t.size.rem(1.0);
        self.hits.clear();
        let drawn = self.drawn.as_ref()?;
        let head = Rect { h: t.size.row.min(area.h), ..area };
        let empty = protocol::spore_network::Canvas::default();
        let carried = self.carry.as_ref().and_then(|carry| carry.moves(cursor, self.rem * self.state.view.zoom)).map(|moves| {
            canvas_edit::preview(&drawn.weave.canvas.clone().unwrap_or_default(), &moves)
        });
        let doc = carried.as_ref().or(preview).or(drawn.weave.canvas.as_ref()).unwrap_or(&empty);
        d.clip(Some(area));
        let (hits, end) = view::head_controls(d, t, &self.state, &drawn.weave.levels, head, cursor);
        self.hits = hits;
        // what the head says stands behind the controls and the legend takes what is left; where it has no room there
        // it takes a row of its own under the head
        let width = head_words.width(d, t);
        let below = width > head.x + head.w - end;
        let row = if below {
            Rect { y: head.y + head.h, h: t.size.row.min((area.h - head.h).max(0.0)), ..head }
        } else {
            Rect { x: end, w: head.x + head.w - end, ..head }
        };
        let legend = Rect { w: if below { head.w } else { head.w - width }, ..head };
        view::legend(d, t, &drawn.graph, legend, end);
        head_words.draw(d, t, row, cursor);
        let top = head.h + if below { row.h } else { 0.0 };
        let canvas = Rect { y: area.y + top, h: (area.h - top).max(0.0), ..area };
        let laid = view::lay(t, &mut self.state, (&drawn.graph, &drawn.frames, doc, Some(&drawn.weave)), cursor, canvas);
        let marked: Vec<usize> = drawn.thread_ids.iter().enumerate()
            .filter(|(_, id)| self.marked.iter().any(|known| known == *id))
            .map(|(index, _)| index)
            .collect();
        let lent = view::Lent {
            weave: Some(&drawn.weave),
            runtime: drawn.runtime,
            german: self.german,
            flow: self.flow,
            lifted: self.hand.hand().and_then(|hand| hand.lifted),
            marked: &marked,
            editing: &|_| None,
        };
        self.hits.extend(view::paint(d, t, &mut self.state, (&drawn.graph, &laid, doc), lent, cursor));
        over(d, &laid, &*self);
        d.clip(None);
        Some(canvas)
    }

    /// The wire the hand holds: from its outlet to the pointer, the inlets it may land in lit.
    pub fn draw_hand(&self, d: &mut DrawList, t: &Tokens, area: Rect, cursor: (f32, f32)) {
        let (Some(hand), Some(drawn)) = (self.hand.hand(), self.drawn.as_ref()) else {
            return;
        };
        d.clip(Some(area));
        let z = self.state.view.zoom;
        let pin_at = |at: At| self.state.pins.iter().find(|(known, _)| *known == at).map(|(_, rect)| *rect);
        let colour = drawn
            .graph
            .nodes
            .get(hand.from.0)
            .and_then(|node| if hand.from.1 { node.outs.get(hand.from.2) } else { node.ins.get(hand.from.2) })
            .map(|pin| pin.signal)
            .map(|signal| t.color.signals.of(signal))
            .unwrap_or(t.color.text);
        if let Some(targets) = hand.targets(drawn, &self.state.opened_ports) {
            let from = targets.from.clone();
            let lifted_id = targets.lifted.clone();
            let reasons: Vec<_> = targets
                .ends()
                .map(|to| {
                    spore_checks::check_wire(&drawn.weave, &from, to, |id| Some(id) == lifted_id.as_deref())
                        .err()
                        .map(|why| why.sentence(Language::English))
                })
                .collect();
            if let Some(preview) = targets.preview(reasons) {
                let radius = t.size.rem(0.64) * z;
                for (at, rect) in &self.state.pins {
                    if !at.1 && preview.allows(*at) {
                        d.ring(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5, radius, colour);
                    }
                }
            }
        }
        if let Some(from) = pin_at(hand.from) {
            let from = (from.x + from.w * 0.5, from.y + from.h * 0.5);
            let wire = Wire::hang(from, cursor, self.rem * z);
            d.wire(&wire, 1.6 * z, colour, &[]);
        }
        d.clip(None);
    }

    /// A press the app did not take for its own, on the `hit` found at `at`: a shift press on a wire lifts it, a pin
    /// is taken into the hand, the widget's selection and pan follow. The gesture the widget made of it comes back for
    /// what only the app knows (a text, a fire, a spore taken).
    pub fn press(&mut self, canvas: &mut dyn Canvas, hit: Hit, at: (f32, f32), shift: bool) -> Option<Gesture> {
        if self.press_wire(canvas, hit, at, shift) {
            return None;
        }
        self.press_event(canvas, Event::Press { hit, at }, at)
    }

    /// A shift press on the bare canvas lifts the closest wire into the hand (a read-only canvas lets it go again).
    pub fn press_wire(&mut self, canvas: &mut dyn Canvas, hit: Hit, at: (f32, f32), shift: bool) -> bool {
        self.last_at = at;
        let Some(drawn) = self.drawn.as_ref() else { return false };
        if !self.hand.press_wire(&drawn.graph, &self.state.wires, Some(hit), shift, at) {
            return false;
        }
        if canvas.read_only() {
            self.hand.cancel();
        }
        true
    }

    /// The widget's own press (or double press) `event` at `at`: a pin is taken into the hand, a spore the document
    /// authors into the carry; every other gesture comes back for the app.
    pub fn press_event(&mut self, canvas: &mut dyn Canvas, event: Event, at: (f32, f32)) -> Option<Gesture> {
        self.last_at = at;
        let drawn = self.drawn.as_ref()?;
        let (_, gesture) = self.state.handle_weave(event, Some(&drawn.weave));
        match gesture {
            Some(Gesture::TakePin(pin)) => {
                if !canvas.read_only() {
                    self.hand.start(hand::Hand::take(&drawn.graph, pin), at);
                }
                None
            }
            // a carry lands at home as a weave change, on an instance as the use's place overwrite
            Some(Gesture::TakeSpore { id, from }) => {
                self.carry = take(drawn, &self.state, self.rem, id, from, &|drawn, id| canvas.authored(drawn, id));
                None
            }
            other => other,
        }
    }

    /// The pointer moved with a drag held.
    pub fn moved(&mut self, at: (f32, f32)) {
        self.last_at = at;
    }

    /// The button let go: the widget's release, and the hand's wire ends as the connect, cut or reconnect it asks (the
    /// app's `command`), the check's sentence where it was refused, or the add offer of a let-go on the empty canvas.
    pub fn release(&mut self, canvas: &mut dyn Canvas) -> Let {
        if let Some(drawn) = &self.drawn {
            let _ = self.state.handle_weave(Event::Release, Some(&drawn.weave));
        }
        if let Some(carry) = self.carry.take() {
            let scale = self.scale();
            return Let::Done(
                carry
                    .moves(self.last_at, scale)
                    .is_some_and(|at| canvas.read_only() || canvas.command(canvas_edit::Command::Move { at })),
            );
        }
        if self.hand.hand().is_none() {
            return Let::Nothing;
        }
        let drop = self.finish_wire();
        if canvas.read_only() {
            return Let::Done(true);
        }
        match drop {
            Some(LetGo::Edit(intent)) => {
                Let::Done(canvas.command(intent.command()))
            }
            Some(LetGo::Add { from, at }) => Let::Add { from, at },
            Some(LetGo::Refused(why)) => {
                canvas.say(why);
                Let::Done(true)
            }
            None => Let::Done(true),
        }
    }

    /// The hand's let-go: the connect, cut or reconnect the drop asks, the add offer of a wire let go on the empty
    /// canvas, or the check's sentence where it was refused.
    fn finish_wire(&mut self) -> Option<LetGo> {
        let weave = self.drawn.as_ref()?.weave.clone();
        self.finish_wire_with(None, Language::English, |from, to, lifted| {
            spore_checks::check_wire(&weave, from, to, |id| Some(id) == lifted)
                .map_err(|why| why.sentence(Language::English))
        })
    }

    /// The hand's let-go at the last pointer place, under an app's own check; `target` stands in for the drop target
    /// found under the pointer (a place the app owns, such as a face laid over the canvas).
    pub fn finish_wire_with(
        &mut self, target: Option<DropTarget>, language: Language,
        check: impl FnOnce(&End, &End, Option<&str>) -> Result<(), String>,
    ) -> Option<LetGo> {
        let drawn = self.drawn.as_ref()?;
        let lifted = self.hand.hand().and_then(|hand| hand.lifted);
        let target = target.unwrap_or_else(|| DropTarget::at(&self.hits, &self.state.wires, self.last_at, lifted));
        let opened: &HashSet<String> = &self.state.opened_ports;
        self.hand.finish_checked(drawn, opened, target, self.last_at, language, check)
    }

    /// A drag is held by the host: a wire in the hand or the widget's box.
    pub fn held(&self) -> bool {
        self.carry.is_some() || self.hand.hand().is_some() || self.state.boxing.is_some()
    }

    /// A leave or cancel lets a wire in the hand go without the change.
    pub fn cancel(&mut self) -> bool {
        let carry = self.carry.take().is_some();
        self.hand.cancel() || carry
    }

    /// A wheel over the canvas: the widget zooms and pans.
    pub fn wheel(&mut self, at: (f32, f32), delta: (f32, f32)) -> bool {
        self.wheel_with(at, delta, false, false)
    }

    /// A wheel or a pinch from a trackpad: `fingers` says two fingers pan, `pinch` that it zooms.
    pub fn wheel_with(&mut self, at: (f32, f32), delta: (f32, f32), fingers: bool, pinch: bool) -> bool {
        if self.drawn.is_none() {
            return false;
        }
        self.state.handle(Event::Wheel { at, delta, fingers, pinch });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Taken {
        commands: Vec<canvas_edit::Command>,
        said: Vec<String>,
        locked: bool,
    }

    impl Canvas for Taken {
        fn command(&mut self, command: canvas_edit::Command) -> bool {
            self.commands.push(command);
            true
        }
        fn read_only(&mut self) -> bool {
            self.locked
        }
        fn say(&mut self, words: String) {
            self.said.push(words);
        }
        fn authored(&self, _: &Drawn, _: &str) -> bool {
            true
        }
    }

    #[test]
    fn a_host_with_nothing_drawn_takes_nothing() {
        let mut host = Host::default();
        let mut app = Taken { commands: Vec::new(), said: Vec::new(), locked: false };
        assert!(host.press(&mut app, Hit::Canvas, (4.0, 4.0), false).is_none());
        assert_eq!(host.release(&mut app), Let::Nothing);
        assert!(!host.held());
        assert!(!host.cancel());
        assert!(!host.wheel((0.0, 0.0), (0.0, 1.0)));
        assert!(app.commands.is_empty() && app.said.is_empty());
    }

    #[test]
    fn a_carry_moves_every_held_spore_by_the_drag_in_rems_and_not_below_the_step() {
        let at = |x, y| Point { x, y };
        let carry = Carry { from: (10.0, 10.0), bases: vec![("a".into(), at(1.0, 2.0)), ("b".into(), at(3.0, 4.0))] };
        assert!(carry.moves((11.0, 10.0), 10.0).is_none());
        assert!(carry.moves((50.0, 10.0), 0.0).is_none());
        let moved = carry.moves((50.0, 30.0), 10.0).unwrap();
        assert_eq!(moved, vec![("a".to_string(), at(5.0, 4.0)), ("b".to_string(), at(7.0, 6.0))]);
    }

    #[test]
    fn a_held_carry_is_held_and_cancel_lets_it_go() {
        let mut host = Host { carry: Some(Carry { from: (0.0, 0.0), bases: Vec::new() }), ..Host::default() };
        assert!(host.held());
        assert!(host.cancel());
        assert!(!host.held());
    }

    #[test]
    fn the_press_remembers_where_it_was() {
        let mut host = Host::default();
        let mut app = Taken { commands: Vec::new(), said: Vec::new(), locked: true };
        host.press(&mut app, Hit::Canvas, (7.0, 9.0), false);
        assert_eq!(host.last_at, (7.0, 9.0));
        host.moved((8.0, 9.0));
        assert_eq!(host.last_at, (8.0, 9.0));
    }

    fn drawn_pair() -> (Drawn, State) {
        let file: serde_json::Value = serde_json::from_str(include_str!("../../../server/schema/api/spore-network.vectors.json")).unwrap();
        let weave: protocol::spore_network::Weave = serde_json::from_value(file["weaves"][0].clone()).unwrap();
        let mut state = State::default();
        let rect = Rect { x: 40.0, y: 20.0, w: 10.0, h: 10.0 };
        state.drawn = weave.spores.iter().map(|spore| (spore.id.clone(), rect)).collect();
        (crate::weave::graph(&weave), state)
    }

    #[test]
    fn a_press_on_an_authored_spore_takes_it_where_it_stands_and_a_selected_set_together() {
        let (drawn, mut state) = drawn_pair();
        let ids: Vec<String> = drawn.weave.spores.iter().map(|spore| spore.id.clone()).collect();
        let yes = |_: &Drawn, _: &str| true;
        let one = take(&drawn, &state, 10.0, ids[0].clone(), (3.0, 4.0), &yes).unwrap();
        assert_eq!(one.from, (3.0, 4.0));
        assert_eq!(one.bases, vec![(ids[0].clone(), Point { x: 4.0, y: 2.0 })]);
        state.selected = ids.clone();
        let all = take(&drawn, &state, 10.0, ids[0].clone(), (3.0, 4.0), &yes).unwrap();
        assert_eq!(all.bases.len(), ids.len());
        assert!(take(&drawn, &state, 10.0, ids[0].clone(), (3.0, 4.0), &|_: &Drawn, _: &str| false).is_none());
    }

    #[test]
    fn only_a_spore_of_the_weave_is_authored_never_a_laid_over_result() {
        let (drawn, _) = drawn_pair();
        assert!(authored(&drawn, &drawn.weave.spores[0].id));
        assert!(!authored(&drawn, "result.s1"));
        assert!(!authored(&drawn, "nobody"));
    }
}
