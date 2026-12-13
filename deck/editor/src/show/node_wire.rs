//! Wiring in the node view, by the same edits as the rows band (deck-show wire_ops.rs decides, this file forwards and
//! draws): the wire in the hand is the canvas host's (deck-spores hand.rs `WireDrag`) and its let-go the one `LetGo`
//! every canvas reads – onto an inlet it wires or moves, on the empty canvas a new wire opens the one add list for its
//! outlet (the pick lands wired) and a lifted one goes, refused it says the row's sentence. A node pressed is the host's
//! `Carry`; let go on a wire it stands between its ends in one step. Ctrl + a right drag cuts the wires it crosses (the
//! row's own stroke). While a wire is in the hand the inlets it may go into light; over one it may not, and where a
//! drop was refused, the core's sentence stands at the pointer.
use std::collections::HashSet;

use super::node_paint::{faded, Cam};
use super::nodes::{NodeHit, NodeView};
use super::{Hit, Host};
use deck_kit::base::canvas;
use deck_kit::base::draw::DrawList;
use deck_kit::base::graph::{Direction, Graph};
use deck_kit::base::signal::SignalTable;
use deck_kit::base::tokens::Tokens;
use deck_kit::base::wire::Wire;
use deck_kit::editor::controls::{self, Rect};
use deck_show::rows::Edit;
use deck_show::wire_ops::{self, At, Held};
use deck_spores::hand::{self, DropTarget, LetGo, WireDrag, WireIntent};
use deck_spores::host::Carry;
use deck_spores::weave::Drawn;
use protocol::spore_network::{Point, Weave};
use protocol::spore_text::Language;

/// how near the pointer is to a wire to be on it, px
const NEAR: f32 = 5.0;

/// What the pointer holds on the row canvas: the host's wire and carry, and the row's cut stroke.
#[derive(Default)]
pub struct Hands {
    /// a wire from an outlet, new or lifted off an inlet (the host's lifecycle: press, drag step, let-go)
    pub wire: WireDrag,
    /// a node pressed, carried once the pointer went the drag step away
    pub carry: Option<Carry>,
    /// a cut: its path on screen
    pub cut: Option<Vec<(f32, f32)>>,
}

impl Hands {
    /// nothing is held
    pub fn is_none(&self) -> bool {
        self.wire.hand().is_none() && self.carry.is_none() && self.cut.is_none()
    }
}

/// The weave drawn as the host's hand reads it: the row's graph as shown, its groups, the thread behind each link.
pub fn drawn(g: &Graph, frames: &deck_spores::state::Frames, w: &Weave) -> Drawn {
    let thread_ids = (0..g.links.len()).map(|i| wire_ops::link_thread(g, i).map(|t| t.id).unwrap_or_default()).collect();
    let runtime = deck_spores::startup::runtime(&deck_spores::startup::read_only(w));
    Drawn { graph: g.clone(), frames: frames.to_vec(), thread_ids, weave: w.clone(), runtime }
}

/// a check run's stroke: from, to, the press that starts it (none: a cut)
type Stroke = ((f32, f32), (f32, f32), Option<Hit>);

/// a short path across the wire near its middle, `half` long to each side (between two of its samples)
fn across(w: &Wire, half: f32) -> ((f32, f32), (f32, f32)) {
    let (m, a, b) = (w.at(0.47), w.at(0.46), w.at(0.48));
    let len = (b.0 - a.0).hypot(b.1 - a.1).max(1e-3);
    let n = (-(b.1 - a.1) / len * half, (b.0 - a.0) / len * half);
    ((m.0 - n.0, m.1 - n.1), (m.0 + n.0, m.1 + n.1))
}

impl NodeView {
    /// the pin under `p`
    pub(super) fn pin_at(&self, p: (f32, f32)) -> Option<At> {
        self.pins.iter().rev().find(|(_, r)| r.has(p.0, p.1)).map(|(at, _)| *at)
    }

    /// where pin `at` is on screen
    pub(super) fn pin_place(&self, at: At) -> Option<(f32, f32)> {
        self.pins.iter().find(|(a, _)| *a == at).map(|(_, r)| (r.x + r.w * 0.5, r.y + r.h * 0.5))
    }

    /// the wire under `p` (its link), where no node covers it
    pub(super) fn wire_at(&self, p: (f32, f32)) -> Option<usize> {
        if self.drawn.iter().any(|(_, r)| self.on_screen(*r).has(p.0, p.1)) {
            return None;
        }
        let near = self.wires.iter().map(|(i, w)| (*i, canvas::to_line(&w.points(), p))).filter(|(_, d)| *d < NEAR);
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }

    /// the wires (their links) the path crosses
    pub(super) fn crossed(&self, path: &[(f32, f32)]) -> Vec<usize> {
        self.wires.iter().filter(|(_, w)| canvas::crosses(path, &w.points())).map(|(i, _)| *i).collect()
    }

    /// the node the carry holds, once it went the drag step away: its place in the graph
    fn carried(&self, cursor: (f32, f32)) -> Option<usize> {
        let carry = self.hand.carry.as_ref()?;
        carry.moves(cursor, self.unit * self.view.zoom)?;
        self.graph.node(&carry.bases.first()?.0)
    }

    /// the wire in the hand as the row's wiring reads it: from which cell's outlet, the stored wire it lifted
    fn held(&self, row: &deck_show::document::Row, wire: hand::Hand) -> Option<Held> {
        let g = &self.graph;
        let node = g.nodes.get(wire.from.0)?;
        let out = node.outs.get(wire.from.2)?.label.clone();
        let lifted = wire.lifted.and_then(|i| wire_ops::link_thread(g, i)).map(|t| row.weave.threads.iter().find(|x| x.id == t.id).cloned().unwrap_or(t));
        Some(Held { from: node.id.clone(), out, signal: wire.signal, lifted: lifted.map(Box::new) })
    }
}

impl Host {
    /// a pin pressed: the core says whether a wire is taken there (the row's), the host's hand holds it; nothing: its
    /// sentence, and the press is the node's
    pub(super) fn pin_press(&mut self, at: At) {
        let show = self.shown().clone();
        let Some(row) = show.rows.get(self.row) else { return };
        let w = deck_show::weave::show_weave(&show, self.row);
        match wire_ops::take_at(&w, row, &self.nodes.graph, at) {
            Ok(held) => {
                let g = &self.nodes.graph;
                let wire = match &held.lifted {
                    None => hand::Hand::take(g, at),
                    Some(t) => (0..g.links.len()).find(|&i| wire_ops::link_thread(g, i).is_some_and(|x| x.id == t.id)).and_then(|i| hand::Hand::lift(g, i)),
                };
                self.nodes.hand.wire.start(wire, self.cursor);
            }
            Err(why) => {
                self.press(Hit::Nodes(NodeHit::Node(at.0)));
                self.status = why;
            }
        }
    }

    /// a node pressed at `from`: the host's carry holds it where it stands
    pub(super) fn node_take(&mut self, id: String, from: (f32, f32)) {
        let n = &self.nodes;
        let place = n.weave.as_ref().and_then(|drawn| deck_spores::host::place_of(drawn, &n.state, n.unit, &id));
        self.nodes.hand.carry = Some(Carry { from, bases: vec![(id, place.unwrap_or(Point { x: 0.0, y: 0.0 }))] });
    }

    /// ctrl + the right button pressed on the canvas: a cut starts
    pub fn nodes_cut(&mut self, x: f32, y: f32) -> bool {
        if !self.nodes_free() || !self.nodes.shown || !self.nodes.canvas.has(x, y) {
            return false;
        }
        self.nodes.hand.cut = Some(vec![(x, y)]);
        true
    }

    /// the pointer moved with a cut in the hand: its path grows
    pub(super) fn hand_move(&mut self, at: (f32, f32)) {
        if let Some(path) = self.nodes.hand.cut.as_mut() {
            if path.last().is_none_or(|l| (l.0 - at.0).hypot(l.1 - at.1) >= 2.0) {
                path.push(at);
            }
        }
    }

    /// what the cut stroke `path` would change, as the core says
    fn cut_edits(&self, path: &[(f32, f32)]) -> Result<Vec<Edit>, String> {
        let Some(row) = self.shown().rows.get(self.row) else { return Ok(Vec::new()) };
        wire_ops::cut_at(row, &self.nodes.graph, &self.nodes.crossed(path))
    }

    /// what letting the carried node go here would change: stood on the wire under it, between its ends; else nothing
    fn carry_edits(&self) -> Result<Vec<Edit>, String> {
        let (n, show) = (&self.nodes, self.shown());
        let Some(row) = show.rows.get(self.row) else { return Ok(Vec::new()) };
        match (n.carried(self.cursor), n.wire_at(self.cursor)) {
            (Some(node), Some(link)) => wire_ops::insert_at(&deck_show::weave::show_weave(show, self.row), row, &n.graph, node, link),
            _ => Ok(Vec::new()),
        }
    }

    /// The host's let-go of the wire in the hand at the pointer: the drop target under it, the row's check (the
    /// shared one, in the row's words), the one `LetGo` out. None: nothing was held, or nothing changes.
    fn wire_let_go(&mut self) -> Option<(LetGo, Held)> {
        let wire = self.nodes.hand.wire.hand()?;
        let show = self.shown().clone();
        let Some(row) = show.rows.get(self.row) else {
            self.nodes.hand.wire.cancel();
            return None;
        };
        let Some(held) = self.nodes.held(row, wire) else {
            self.nodes.hand.wire.cancel();
            return None;
        };
        let at = self.cursor;
        let target = match self.hit(at.0, at.1) {
            Some(Hit::Nodes(hit)) => DropTarget::at(&[(Rect { x: at.0 - 1.0, y: at.1 - 1.0, w: 2.0, h: 2.0 }, hit)], &self.nodes.wires, at, wire.lifted),
            _ => DropTarget::Elsewhere,
        };
        let w = deck_show::weave::show_weave(&show, self.row);
        let n = &mut self.nodes;
        let Some(drawn) = n.weave.as_ref() else {
            n.hand.wire.cancel();
            return None;
        };
        // every port of the row's spores is a pin of the graph shown: none is hidden for being unused
        let opened: HashSet<String> = drawn.weave.spores.iter().map(|s| s.id.clone()).collect();
        let g = &n.state.graph;
        let check = |_: &protocol::spore_network::End, _: &protocol::spore_network::End, _: Option<&str>| match target {
            DropTarget::Pin(pin) => wire_ops::lands_at(&w, row, g, &held, pin).map(|_| ()),
            _ => Ok(()),
        };
        let let_go = n.hand.wire.finish_checked(drawn, &opened, target, at, Language::English, check)?;
        Some((let_go, held))
    }

    /// The button let go with something in the hand: the core's edits are made as one step; refused, its sentence
    /// stays where the pointer is. A new wire let go on the blank canvas opens the add list there, wired to its outlet.
    pub(super) fn hand_release(&mut self, library: &[deck_spores::registry::LibraryItem]) {
        let edits = if let Some(path) = self.nodes.hand.cut.take() {
            self.cut_edits(&path)
        } else if self.nodes.hand.carry.is_some() {
            let edits = self.carry_edits();
            self.nodes.hand.carry = None;
            edits
        } else {
            let row = self.shown().rows.get(self.row).map(|r| r.id.clone()).unwrap_or_default();
            match self.wire_let_go() {
                None => return,
                Some((LetGo::Add { from, at }, _)) => {
                    if self.locked {
                        self.refuse(super::live::LOCKED.to_string());
                        self.refused = Some(at);
                    } else if !self.open_row_spore_add(at, Some(&from), false, "", library) {
                        self.refused = Some(at);
                    }
                    return;
                }
                Some((LetGo::Refused(why), _)) => Err(why),
                Some((LetGo::Edit(intent), held)) => Ok(match intent {
                    WireIntent::Connect { to, .. } | WireIntent::Reconnect { to, .. } => wire_ops::let_go(&row, &held, Some((&to.spore, &to.port))),
                    WireIntent::Cut { .. } => wire_ops::let_go(&row, &held, None),
                }.into_iter().collect()),
            }
        };
        let done = match edits {
            Ok(edits) if edits.is_empty() => return,
            Ok(_) if self.locked => Err(super::live::LOCKED.to_string()),
            Ok(edits) => Ok(edits),
            Err(why) => Err(why),
        };
        let refused = match done {
            Ok(edits) => !self.edit_rows_all(&edits),
            Err(why) => {
                self.refuse(why);
                true
            }
        };
        if refused {
            self.refused = Some(self.cursor);
        }
    }

    /// A check run's gesture (`--node-wire`), the pointer's own path through press, move and release:
    /// `wire:FROM.OUT>TO.IN`, `lift:TO.IN>TO.IN` (or `lift:TO.IN>` into nothing), `cut:FROM.OUT>TO.IN`,
    /// `insert:NODE@FROM.OUT>TO.IN`; `,hold` keeps the button down over the target, `,air` on the way to it.
    pub(super) fn script_node_wire(&mut self, spec: &str, release: bool) {
        let (spec, stay) = match spec.rsplit_once(',') {
            Some((s, "hold")) => (s, Some(1.0)),
            Some((s, "air")) => (s, Some(0.6)),
            _ => (spec, None),
        };
        if release {
            if stay.is_none() {
                self.release();
            }
            let wires: Vec<String> = self.shown().rows.get(self.row).map(|r| r.weave.threads.iter().map(deck_show::wiring::words).collect()).unwrap_or_default();
            tracing::info!("node-wire {spec}: wires [{}] · {}", wires.join(", "), self.status);
            return;
        }
        let Some((kind, rest)) = spec.split_once(':') else { return tracing::error!("--node-wire: KIND:… expected, not {spec}") };
        let g = self.nodes.graph.clone();
        let pin = |s: &str, out: bool| -> Option<At> {
            let (node, label) = s.split_once('.')?;
            let i = g.node(node)?;
            let pins = if out { &g.nodes[i].outs } else { &g.nodes[i].ins };
            Some((i, out, pins.iter().position(|p| p.label == label)?))
        };
        let link = |s: &str| -> Option<usize> {
            let (from, to) = s.split_once('>')?;
            let (a, b) = (pin(from, true)?, pin(to, false)?);
            g.links.iter().position(|l| l.from == (a.0, a.2) && l.to == (b.0, b.2))
        };
        let wire = |host: &Host, i: usize| host.nodes.wires.iter().find(|(k, _)| *k == i).map(|(_, w)| *w);
        let path: Option<Stroke> = match kind {
            "wire" | "lift" => rest.split_once('>').and_then(|(a, b)| {
                let from = pin(a, kind == "wire")?;
                let at = self.nodes.pin_place(from)?;
                let to = match b.is_empty() {
                    true => (at.0, self.nodes.canvas.y + self.nodes.canvas.h - 12.0),
                    false => self.nodes.pin_place(pin(b, false)?)?,
                };
                Some((at, to, Some(Hit::Nodes(NodeHit::Pin(from.0, from.1, from.2)))))
            }),
            "cut" => link(rest).and_then(|i| wire(self, i)).map(|w| {
                let (a, b) = across(&w, 18.0);
                (a, b, None)
            }),
            "insert" => rest.split_once('@').and_then(|(node, on)| {
                let i = g.node(node)?;
                let body = self.nodes.on_screen(self.nodes.drawn.get(i)?.1);
                let w = wire(self, link(on)?)?;
                let free = [0.5, 0.4, 0.6, 0.3, 0.7].into_iter().map(|t| w.at(t)).find(|p| self.nodes.wire_at(*p).is_some())?;
                Some(((body.x + body.w * 0.5, body.y + body.h * 0.5), free, Some(Hit::Nodes(NodeHit::Node(i)))))
            }),
            _ => None,
        };
        let Some((from, to, hit)) = path else { return tracing::error!("--node-wire: nothing to take for {spec} in this row's graph") };
        self.cursor = from;
        match hit {
            Some(h) => self.press(h),
            None => {
                self.nodes_cut(from.0, from.1);
            }
        }
        let k = stay.unwrap_or(1.0);
        self.pointer(from.0 + (to.0 - from.0) * 0.5 * k, from.1 + (to.1 - from.1) * 0.5 * k);
        self.pointer(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k);
    }
}

impl Host {
    /// A check run's row add (`--gesture show,row-add`): `row-add` right-clicks the blank row canvas, `row-add:pick`
    /// then picks the first line, `row-add:pick:WORDS` types WORDS into the list and picks the first line found
    /// (`row-add:pick:mixer`), `row-add:wire:NODE.OUT` drags that outlet onto the blank canvas and lets it go. The
    /// menu (or the added spore) stays for the shot; `release` is the gesture's second step.
    pub(super) fn script_row_add(&mut self, spec: &str, release: bool) {
        let rest = spec.strip_prefix("row-add").unwrap_or(spec);
        let blank = if release { None } else { self.nodes_blank() };
        if !release && blank.is_none() {
            return tracing::error!("--gesture show,{spec}: no blank place on the row canvas");
        }
        let blank = blank.unwrap_or(self.cursor);
        match (rest.strip_prefix(":wire:"), release) {
            (Some(out), false) => {
                let g = &self.nodes.graph;
                let at = out.split_once('.').and_then(|(node, label)| {
                    let i = g.node(node)?;
                    Some((i, true, g.nodes[i].outs.iter().position(|p| p.label == label)?))
                });
                let Some((at, from)) = at.and_then(|at| Some((at, self.nodes.pin_place(at)?))) else {
                    let outs: Vec<String> = g.nodes.iter().flat_map(|n| n.outs.iter().map(move |p| format!("{}.{}", n.id, p.label))).collect();
                    return tracing::error!("--gesture show,{spec}: no outlet {out} on the row canvas, it has {}", outs.join(", "));
                };
                self.cursor = from;
                self.press(Hit::Nodes(NodeHit::Pin(at.0, at.1, at.2)));
                self.pointer((from.0 + blank.0) * 0.5, (from.1 + blank.1) * 0.5);
                self.pointer(blank.0, blank.1);
            }
            (Some(_), true) => self.release(),
            (None, false) => {
                self.cursor = blank;
                self.context(blank.0, blank.1);
            }
            (None, true) if rest == ":pick" || rest.starts_with(":pick:") => {
                if let Some(words) = rest.strip_prefix(":pick:") {
                    self.context_key(&winit::keyboard::Key::Character(words.replace('+', " ").into()));
                }
                self.context_key(&winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter));
            }
            (None, true) => {}
        }
        let spores: Vec<String> = self.shown().rows.get(self.row).map(|r| r.weave.spores.iter().map(|s| s.id.clone()).collect()).unwrap_or_default();
        tracing::info!("row-add {spec}: menu {}; spores [{}]; {}", self.context.is_some(), spores.join(", "), self.status);
    }
}

/// what the hand marks among the wires drawn: the lifted wire (hidden: it hangs from the hand), and the wires a let-go
/// here would take or stand on (lit)
pub fn marks(host: &Host) -> (Option<usize>, Vec<usize>) {
    let n = &host.nodes;
    let lifted = n.hand.wire.hand().and_then(|wire| wire.lifted);
    let edits = match (&n.hand.cut, &n.hand.carry) {
        (Some(path), _) => host.cut_edits(path),
        (None, Some(_)) => host.carry_edits(),
        (None, None) => return (lifted, Vec::new()),
    };
    let lit = match edits {
        Ok(edits) => {
            let gone = |i: &usize| edits.iter().any(|e| matches!(e, Edit::Unwire { thread, .. } if wire_ops::link_thread(&n.graph, *i).as_ref() == Some(thread)));
            (0..n.graph.links.len()).filter(gone).collect()
        }
        Err(_) => Vec::new(),
    };
    (lifted, lit)
}

/// The hand over the nodes: the wire from its outlet to the pointer with the inlets it may go into lit, the cut's
/// path, the carried node's outline; the core's sentence at the pointer where a let-go would be refused. No hand: the
/// pin under the pointer is ready.
pub fn draw(d: &mut DrawList, t: &Tokens, host: &Host, cam: &Cam, canvas: Rect) {
    let (n, cursor, z) = (&host.nodes, host.cursor, cam.view.zoom);
    let r = t.size.rem(0.32) * z;
    if n.hand.is_none() {
        if let Some((at, p)) = n.pin_at(cursor).and_then(|at| Some((at, n.pin_place(at)?))) {
            let pin = n.graph.nodes.get(at.0).and_then(|x| if at.1 { x.outs.get(at.2) } else { x.ins.get(at.2) });
            if let Some(pin) = pin {
                d.disc(p.0, p.1, r * 2.2, faded(t.color.signals.of(pin.signal), 0.22));
            }
        }
        return;
    }
    let show = host.shown();
    let Some(row) = show.rows.get(host.row) else { return };
    let say = |d: &mut DrawList, why: &str| controls::chip(d, t, (cursor.0 + 12.0, cursor.1 + 10.0), canvas.x + canvas.w, why, true);
    if let Some(held) = n.hand.wire.hand().and_then(|wire| n.held(row, wire)) {
        let c = t.color.signals.of(held.signal);
        let w = deck_show::weave::show_weave(show, host.row);
        for (i, k) in wire_ops::targets(&w, row, &n.graph, &held) {
            if let Some(p) = n.pin_place((i, false, k)) {
                d.disc(p.0, p.1, r * 2.2, faded(c, 0.25));
                d.ring(p.0, p.1, r * 1.7, faded(c, 0.9));
            }
        }
        let from = n.graph.node(&held.from).and_then(|i| Some((i, true, n.graph.nodes[i].outs.iter().position(|p| p.label == held.out)?))).and_then(|at| n.pin_place(at));
        if let Some(from) = from {
            let step = cam.unit * z;
            let w = if cam.dir == Direction::Lr { Wire::hang(from, cursor, step) } else { Wire::drop(from, cursor, step) };
            d.wire(&w, 1.6 * z * held.signal.weight(), c, &[]);
            d.disc(cursor.0, cursor.1, r * 0.8, c);
        }
        if let Some(Err(why)) = n.pin_at(cursor).filter(|at| !at.1).map(|at| wire_ops::lands_at(&w, row, &n.graph, &held, at)) {
            say(d, &why);
        }
    }
    if let Some(path) = &n.hand.cut {
        for p in path.windows(2) {
            d.segment(p[0], p[1], 1.5, t.color.danger);
        }
        if let Err(why) = host.cut_edits(path) {
            say(d, &why);
        }
    }
    if let Some(carry) = &n.hand.carry {
        let Some(body) = n.carried(cursor).and_then(|i| n.drawn.get(i)).map(|(_, b)| n.on_screen(*b)) else { return };
        let (x, y) = (body.x + cursor.0 - carry.from.0, body.y + cursor.1 - carry.from.1);
        let radius = t.size.radius * 1.5 * z;
        d.round_rect(x, y, body.w, body.h, radius, faded(t.color.text, 0.08));
        d.outline(x, y, body.w, body.h, (radius, 1.0), faded(t.color.text, 0.8));
        if let Err(why) = host.carry_edits() {
            say(d, &why);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::author;
    use super::super::rows::tests::{host_with, H, W};
    use super::*;
    use deck_kit::base::tokens::Theme;
    use deck_show::wiring;
    use deck_kit::base::signal::Signal;

    const SHOW: &str = r#"{ "id": "wired", "version": 1, "toons": ["catpope"],
        "outlets": [{ "id": "wall" }, { "id": "floor" }, { "id": "sky" }],
        "rows": [{ "id": "one", "cells": {
            "wall": { "mode": "play", "piece": "scene:keys", "values": { "speed": 0.5 } },
            "floor": { "mode": "play", "piece": "scene:bells", "values": { "glow": 1.0 } },
            "sky": { "mode": "play", "piece": "scene:keys" } } }] }"#;

    fn frame(host: &mut Host) -> DrawList {
        let (mut d, t) = (DrawList::new(0.6), Tokens::new(Theme::Night, 16.0));
        host.hits.clear();
        author::draw(&mut d, &t, host, W, H, (-10.0, -10.0));
        d
    }

    fn host(wires: &[protocol::spore_network::Thread]) -> Host {
        let mut host = host_with(SHOW);
        let mut s = host.shown().clone();
        s.rows[0].weave.threads = wires.to_vec();
        host.changed(s);
        frame(&mut host);
        host
    }

    fn pin(host: &Host, node: &str, out: bool, label: &str) -> At {
        let g = &host.nodes.graph;
        let i = g.node(node).unwrap();
        let pins = if out { &g.nodes[i].outs } else { &g.nodes[i].ins };
        (i, out, pins.iter().position(|p| p.label == label).unwrap())
    }

    /// the pointer pressed on a pin as the window would: by what lies under it
    fn press_pin(host: &mut Host, node: &str, out: bool, label: &str) {
        let at = pin(host, node, out, label);
        host.cursor = host.nodes.pin_place(at).expect("the pin on screen");
        let hit = host.hit(host.cursor.0, host.cursor.1).unwrap();
        assert_eq!(hit, Hit::Nodes(NodeHit::Pin(at.0, at.1, at.2)), "a pin lies over its node");
        host.press(hit);
    }

    fn wires(host: &Host) -> Vec<protocol::spore_network::Thread> {
        host.shown().rows[0].weave.threads.clone()
    }

    fn link(host: &Host, w: &protocol::spore_network::Thread) -> Wire {
        let g = &host.nodes.graph;
        let i = (0..g.links.len()).find(|&i| wire_ops::link_thread(g, i).as_ref() == Some(w)).unwrap();
        host.nodes.wires.iter().find(|(k, _)| *k == i).unwrap().1
    }

    #[test]
    fn a_drag_from_an_outlet_into_an_inlet_wires_them_and_a_refused_drop_says_why_at_the_pointer() {
        let mut host = host(&[]);
        press_pin(&mut host, "wall", true, "ends");
        assert!(host.nodes.hand.wire.hand().is_some_and(|h| h.lifted.is_none()));
        let glow = host.nodes.pin_place(pin(&host, "floor", false, "glow")).unwrap();
        host.pointer(glow.0, glow.1);
        let d = frame(&mut host);
        assert!(d.texts().contains(&"wall ends → floor glow: event does not feed control"), "held over an inlet it does not feed: the core's sentence");
        host.release();
        assert!(wires(&host).is_empty());
        assert_eq!(host.refused, Some(glow), "refused where it was let go");
        assert!(host.bad && host.status.ends_with("event does not feed control"), "{}", host.status);
        frame(&mut host);
        press_pin(&mut host, "wall", true, "ends");
        let fire = host.nodes.pin_place(pin(&host, "floor", false, "fire")).unwrap();
        host.pointer(fire.0, fire.1);
        assert!(!frame(&mut host).texts().iter().any(|x| x.contains("does not feed")));
        host.release();
        assert_eq!(wires(&host), [wiring::thread("wall", "ends", "floor", "fire", Signal::Event)], "{}", host.status);
        assert!(host.nodes.hand.is_none());
    }

    #[test]
    fn a_wired_inlet_lifts_its_wire_onto_another_inlet_or_into_nothing() {
        let mut host = host(&[wiring::thread("wall", "ends", "floor", "fire", Signal::Event)]);
        press_pin(&mut host, "floor", false, "fire");
        assert!(host.nodes.hand.wire.hand().is_some_and(|h| h.lifted.is_some()));
        assert!(marks(&host).0.is_some(), "the lifted wire hangs from the hand, not from its inlet");
        let sky = host.nodes.pin_place(pin(&host, "sky", false, "fire")).unwrap();
        host.pointer(sky.0, sky.1);
        host.release();
        assert_eq!(wires(&host), [wiring::thread("wall", "ends", "sky", "fire", Signal::Event)], "{}", host.status);
        frame(&mut host);
        press_pin(&mut host, "sky", false, "fire");
        let c = host.nodes.canvas;
        host.pointer(c.x + 3.0, c.y + c.h - 3.0);
        host.release();
        assert!(wires(&host).is_empty(), "{}", host.status);
    }

    /// #1209 U5: the let-go is the host's one `LetGo` – a lifted wire let go on a node, not on the empty canvas, stays
    #[test]
    fn a_lifted_wire_let_go_on_a_node_stays_as_on_every_canvas() {
        let w = wiring::thread("wall", "ends", "floor", "fire", Signal::Event);
        let mut host = host(std::slice::from_ref(&w));
        press_pin(&mut host, "floor", false, "fire");
        let sky = host.nodes.graph.node("sky").unwrap();
        let body = host.nodes.on_screen(host.nodes.drawn[sky].1);
        host.pointer(body.x + body.w * 0.5, body.y + body.h * 0.5);
        host.release();
        assert!(host.nodes.hand.is_none());
        assert_eq!(wires(&host), [w], "{}", host.status);
        assert!(!host.bad, "{}", host.status);
    }

    #[test]
    fn ctrl_and_a_right_drag_cuts_the_wires_it_crosses_in_one_step() {
        let (a, b) = (wiring::thread("wall", "ends", "floor", "fire", Signal::Event), wiring::thread("wall", "ends", "sky", "fire", Signal::Event));
        let mut host = host(&[a.clone(), b.clone()]);
        let (over_a, over_b) = (across(&link(&host, &a), 6.0), across(&link(&host, &b), 6.0));
        assert!(host.nodes_cut(over_a.0 .0, over_a.0 .1));
        for p in [over_a.1, over_b.0, over_b.1] {
            host.pointer(p.0, p.1);
        }
        assert_eq!(marks(&host).1.len(), 2, "both lit while the cut is held");
        host.release();
        assert!(wires(&host).is_empty(), "{}", host.status);
        assert_eq!(host.status.matches("unwired").count(), 2, "one change for both: {}", host.status);
        // only the row's own wire crossed: refused in the core's words
        frame(&mut host);
        let g = host.nodes.graph.clone();
        let own = host.nodes.wires.iter().find(|(i, _)| g.nodes[g.links[*i].from.0].id == deck_show::nodes::ROW).unwrap().1;
        let (from, to) = across(&own, 4.0);
        assert!(host.nodes_cut(from.0, from.1));
        host.pointer(to.0, to.1);
        host.release();
        assert!(host.bad && host.status.starts_with("nothing cut"), "{}", host.status);
        assert!(!host.nodes_cut(-5.0, -5.0), "beside the canvas no cut starts");
    }

    #[test]
    fn a_node_dragged_onto_a_wire_stands_between_its_ends_in_one_step() {
        let w = wiring::thread("wall", "ends", "floor", "fire", Signal::Event);
        let mut host = host(std::slice::from_ref(&w));
        let sky = host.nodes.graph.node("sky").unwrap();
        let body = host.nodes.on_screen(host.nodes.drawn[sky].1);
        let on = [0.5, 0.4, 0.6, 0.3, 0.7].into_iter().map(|t| link(&host, &w).at(t)).find(|p| host.nodes.wire_at(*p).is_some()).expect("the wire clear of the nodes");
        host.cursor = (body.x + body.w * 0.5, body.y + 6.0);
        host.press(Hit::Nodes(NodeHit::Node(sky)));
        host.pointer(on.0, on.1);
        assert_eq!(marks(&host).1.len(), 1, "the wire it would stand on is lit");
        host.release();
        assert_eq!(wires(&host), [wiring::thread("wall", "ends", "sky", "fire", Signal::Event), wiring::thread("sky", "ends", "floor", "fire", Signal::Event)], "{}", host.status);
        assert_eq!(host.status, "row 1 one: unwired wall ends → floor fire; row 1 one: wired wall ends → sky fire; row 1 one: wired sky ends → floor fire", "one change");
        // a click without a drag only selects; a node dropped beside every wire changes nothing
        frame(&mut host);
        host.press(Hit::Nodes(NodeHit::Node(sky)));
        host.release();
        let c = host.nodes.canvas;
        host.press(Hit::Nodes(NodeHit::Node(sky)));
        host.pointer(c.x + 3.0, c.y + c.h - 3.0);
        host.release();
        assert_eq!(wires(&host).len(), 2);
        assert!(!host.bad, "{}", host.status);
    }

    /// #1208 U5: a new wire let go on the blank canvas opens the one add list for its outlet; the listener picked lands
    /// wired to it, its thread stored on the row and projected
    #[test]
    fn a_wire_let_go_on_the_blank_canvas_adds_a_listener_wired_to_it() {
        let mut host = host(&[]);
        let blank = host.nodes_blank().expect("a blank place on the row canvas");
        press_pin(&mut host, "wall", true, "ends");
        host.pointer(blank.0, blank.1);
        host.release();
        assert!(host.nodes.hand.is_none());
        let lines = host.context_lines();
        assert!(!lines.is_empty(), "the add list opens where the wire was let go: {}", host.status);
        host.context_key(&winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter));
        assert!(!host.bad, "{}", host.status);
        let row = &host.shown().rows[0];
        let added = row.weave.spores.last().unwrap_or_else(|| panic!("a listener stored: {lines:?} {}", host.status));
        let wire = row.weave.threads.iter().find(|t| t.to.spore == added.id).expect("the let-go wire ends in it");
        assert_eq!((wire.from.spore.as_str(), wire.from.port.as_str()), ("wall", "ends"));
        let projected = deck_show::weave::show_weave(host.shown(), 0);
        assert!(projected.threads.iter().any(|t| t.id == wire.id), "the wire is drawn with the row's weave");
        assert!(projected.spores.iter().any(|s| s.id == added.id && s.home.is_some()));
    }

    /// a lifted wire let go on the blank canvas still goes, and a locked show opens no add list for a new one
    #[test]
    fn a_lifted_wire_goes_and_a_locked_show_offers_no_add() {
        let w = wiring::thread("wall", "ends", "floor", "fire", Signal::Event);
        let mut host = host(std::slice::from_ref(&w));
        let blank = host.nodes_blank().unwrap();
        press_pin(&mut host, "floor", false, "fire");
        host.pointer(blank.0, blank.1);
        host.release();
        assert!(wires(&host).is_empty() && host.context.is_none(), "{}", host.status);
        frame(&mut host);
        host.locked = true;
        press_pin(&mut host, "wall", true, "ends");
        host.pointer(blank.0, blank.1);
        host.release();
        assert!(host.context.is_none());
        assert_eq!(host.status, super::super::live::LOCKED);
    }

    /// #1208 U6: the scripted row add opens the menu on the blank canvas, by a right click or by a wire let go
    #[test]
    fn the_scripted_row_add_leaves_the_menu_open() {
        let mut host = host(&[]);
        host.script_row_add("row-add", false);
        assert!(host.context_lines().iter().any(|l| l == "By hand"), "{:?}", host.context_lines());
        let mut host = self::host(&[]);
        host.script_row_add("row-add:wire:wall.ends", false);
        assert!(host.nodes.hand.wire.hand().is_some());
        host.script_row_add("row-add:wire:wall.ends", true);
        assert!(host.context.is_some(), "{}", host.status);
        let mut host = self::host(&[]);
        host.script_row_add("row-add:pick:mixer", false);
        host.script_row_add("row-add:pick:mixer", true);
        assert!(host.context.is_none(), "{}", host.status);
        assert_eq!(host.shown().rows[0].weave.spores.last().map(|s| s.kind.as_str()), Some("mixer"), "the typed line is the one added");
    }

    #[test]
    fn a_locked_show_takes_no_wire_cut_or_insert() {
        let w = wiring::thread("wall", "ends", "floor", "fire", Signal::Event);
        let mut host = host(std::slice::from_ref(&w));
        host.locked = true;
        let (from, to) = across(&link(&host, &w), 6.0);
        assert!(host.nodes_cut(from.0, from.1));
        host.pointer(to.0, to.1);
        host.release();
        assert_eq!(wires(&host), [w]);
        assert_eq!(host.status, super::super::live::LOCKED);
    }
}
