//! Wire gestures with inline contract fixtures to keep preview and drop parity tested together.
use std::collections::HashSet;

use deck_kit::base::{graph::Graph, signal::Signal};
use deck_kit::editor::controls::Rect;
use protocol::spore_checks::{self, Socket, WireRefusal};
use protocol::spore_network::{Direction, End, InterfaceAccepts};
use protocol::spore_text::Language;

use crate::{weave::Drawn, Hit};

type Pin = crate::At;

#[derive(Clone, Copy)]
pub struct Hand {
    pub from: Pin,
    pub signal: Signal,
    pub lifted: Option<usize>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Drop {
    Weave { from: Pin, to: Pin },
    Cut(usize),
    Reconnect { thread: usize, to: Pin },
}

/// A wire edit expressed in the projected weave's IDs, without layout indices.
#[derive(Debug, PartialEq)]
pub enum WireIntent {
    Connect { from: End, to: End },
    Cut { thread: String },
    Reconnect { thread: String, to: End },
}

impl WireIntent {
    /// The canvas edit that is this intent, for a host whose document takes `authoring::edit` commands.
    pub fn command(self) -> crate::authoring::edit::Command {
        use crate::authoring::edit::Command;
        match self {
            Self::Connect { from, to } => Command::Connect { from, to },
            Self::Cut { thread } => Command::Cut { thread },
            Self::Reconnect { thread, to } => Command::Reconnect { thread, to },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropTarget {
    Pin(Pin),
    Blank,
    Elsewhere,
}

impl DropTarget {
    pub fn at(
        hits: &[(Rect, Hit)], wires: &[(usize, deck_kit::base::wire::Wire)], at: (f32, f32), lifted: Option<usize>,
    ) -> Self {
        match hits.iter().rev().find(|(rect, _)| rect.has(at.0, at.1)).map(|(_, hit)| hit) {
            Some(Hit::Pin(node, out, pin)) => Self::Pin((*node, *out, *pin)),
            Some(Hit::Canvas) if closest_wire(wires, at, lifted).is_none() => Self::Blank,
            _ => Self::Elsewhere,
        }
    }
}

#[derive(Debug, PartialEq)]
/// What a wire let go asks, the same for every host: an edit, the add offer of the empty canvas, or the check's sentence.
pub enum LetGo {
    Edit(WireIntent),
    Add { from: End, at: (f32, f32) },
    Refused(String),
}

pub struct WireTargets {
    pub from: End,
    pub lifted: Option<String>,
    targets: Vec<(Pin, End)>,
}

impl WireTargets {
    pub fn ends(&self) -> impl Iterator<Item = &End> {
        self.targets.iter().map(|(_, end)| end)
    }

    pub fn preview(self, reasons: Vec<Option<String>>) -> Option<WirePreview> {
        (reasons.len() == self.targets.len()).then_some(WirePreview { targets: self, reasons })
    }
}

pub struct WirePreview {
    targets: WireTargets,
    reasons: Vec<Option<String>>,
}

impl WirePreview {
    pub fn allows(&self, pin: Pin) -> bool {
        self.targets.targets.iter().zip(&self.reasons)
            .any(|((target, _), reason)| *target == pin && reason.is_none())
    }

    pub fn check(&self, from: &End, to: &End, lifted: Option<&str>, language: Language) -> Result<(), String> {
        if from == &self.targets.from && lifted == self.targets.lifted.as_deref() {
            if let Some((_, reason)) = self.targets.targets.iter().zip(&self.reasons).find(|((_, end), _)| end == to) {
                return reason.clone().map_or(Ok(()), Err);
            }
        }
        Err(WireRefusal::MissingPort.sentence(language))
    }
}

fn end(drawn: &Drawn, opened: &HashSet<String>, pin: Pin) -> Option<End> {
    let (spore, port) = crate::weave::pin_port(&drawn.weave, &drawn.graph, opened, pin)?;
    Some(End { spore: spore.id.clone(), port: port.id.clone() })
}

impl Drop {
    pub fn intent(self, drawn: &Drawn, opened: &HashSet<String>) -> Option<WireIntent> {
        let end = |pin| end(drawn, opened, pin);
        let thread_id = |index| drawn.thread_ids.get(index).cloned();
        Some(match self {
            Self::Weave { from, to } => WireIntent::Connect { from: end(from)?, to: end(to)? },
            Self::Cut(index) => WireIntent::Cut { thread: thread_id(index)? },
            Self::Reconnect { thread, to } => WireIntent::Reconnect { thread: thread_id(thread)?, to: end(to)? },
        })
    }
}

fn closest_wire(wires: &[(usize, deck_kit::base::wire::Wire)], at: (f32, f32), lifted: Option<usize>) -> Option<usize> {
    wires.iter().filter(|(index, _)| Some(*index) != lifted)
        .map(|(index, wire)| (*index, deck_kit::base::canvas::to_line(&wire.points(), at)))
        .filter(|(_, distance)| *distance < 5.0).min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, _)| index)
}

/// Pointer lifecycle shared by hosts. Releasing a click or cancelling never writes a cable.
#[derive(Default)]
pub struct WireDrag {
    held: Option<(Hand, (f32, f32))>,
}

impl WireDrag {
    /// Shift-press the closest drawn cable on the canvas. Pins and cards take priority.
    pub fn press_wire(&mut self, graph: &Graph, wires: &[(usize, deck_kit::base::wire::Wire)], hit: Option<crate::Hit>, shift: bool, at: (f32, f32)) -> bool {
        if !shift || !matches!(hit, None | Some(crate::Hit::Canvas)) { return false; }
        let Some(hand) = closest_wire(wires, at, None).and_then(|index| Hand::lift(graph, index)) else { return false };
        self.start(Some(hand), at);
        true
    }

    pub fn key(&mut self, key: crate::input::Key) -> bool {
        matches!(key, crate::input::Key::Escape) && self.cancel()
    }

    pub fn start(&mut self, hand: Option<Hand>, at: (f32, f32)) {
        self.held = hand.map(|hand| (hand, at));
    }

    pub fn hand(&self) -> Option<Hand> {
        self.held.map(|(hand, _)| hand)
    }

    pub fn cancel(&mut self) -> bool {
        self.held.take().is_some()
    }

    pub fn finish(&mut self, graph: &Graph, pin: Option<Pin>, at: (f32, f32)) -> Option<Drop> {
        self.finish_drag(at)?.release(graph, pin)
    }

    fn finish_drag(&mut self, at: (f32, f32)) -> Option<Hand> {
        let (hand, from) = self.held.take()?;
        ((at.0 - from.0).hypot(at.1 - from.1) >= crate::pick::DRAG).then_some(hand)
    }

    pub fn finish_outlet(&mut self, drawn: &Drawn, opened: &HashSet<String>, at: (f32, f32)) -> Option<End> {
        self.finish_drag(at)?.outlet(drawn, opened)
    }

    /// The check is supplied by the owning canvas. Rigs use their canonical projection for group aliases.
    pub fn finish_checked(
        &mut self, drawn: &Drawn, opened: &HashSet<String>, target: DropTarget, at: (f32, f32),
        language: Language, check: impl FnOnce(&End, &End, Option<&str>) -> Result<(), String>,
    ) -> Option<LetGo> {
        let hand = self.finish_drag(at)?;
        match target {
            DropTarget::Elsewhere => None,
            DropTarget::Blank => Some(match hand.lifted {
                Some(thread) => LetGo::Edit(Drop::Cut(thread).intent(drawn, opened)?),
                None => LetGo::Add { from: end(drawn, opened, hand.from)?, at },
            }),
            DropTarget::Pin(pin) => {
                if hand.lifted.and_then(|index| drawn.graph.links.get(index))
                    .is_some_and(|link| !pin.1 && link.to == (pin.0, pin.2))
                {
                    return None;
                }
                if let Err(why) = hand.check_target(drawn, opened, pin, language, check) {
                    return Some(LetGo::Refused(why));
                }
                let drop = match hand.lifted {
                    Some(thread) => Drop::Reconnect { thread, to: pin },
                    None => Drop::Weave { from: hand.from, to: pin },
                };
                Some(LetGo::Edit(drop.intent(drawn, opened)?))
            }
        }
    }
}

impl Hand {
    pub fn outlet(self, drawn: &Drawn, opened: &HashSet<String>) -> Option<End> {
        self.lifted.is_none().then(|| end(drawn, opened, self.from)).flatten()
    }

    pub fn targets(self, drawn: &Drawn, opened: &HashSet<String>) -> Option<WireTargets> {
        let from = end(drawn, opened, self.from)?;
        let lifted = match self.lifted {
            Some(index) => Some(drawn.thread_ids.get(index)?.clone()),
            None => None,
        };
        let targets = drawn.graph.nodes.iter().enumerate().flat_map(|(node, graph_node)| {
            (0..graph_node.ins.len()).filter_map(move |index| {
                let pin = (node, false, index);
                Some((pin, end(drawn, opened, pin)?))
            })
        }).collect();
        Some(WireTargets { from, lifted, targets })
    }

    pub fn take(graph: &Graph, pin: Pin) -> Option<Self> {
        let (from, lifted) = if pin.1 {
            (pin, None)
        } else {
            let (i, link) = graph.links.iter().enumerate().find(|(_, link)| link.to == (pin.0, pin.2))?;
            ((link.from.0, true, link.from.1), Some(i))
        };
        let signal = graph.nodes.get(from.0)?.outs.get(from.2)?.signal;
        Some(Self { from, signal, lifted })
    }

    pub fn lift(graph: &Graph, thread: usize) -> Option<Self> {
        let link = graph.links.get(thread)?;
        let from = (link.from.0, true, link.from.1);
        let mut hand = Self::take(graph, from)?;
        hand.lifted = Some(thread);
        Some(hand)
    }

    pub fn fits(self, graph: &Graph, to: Pin) -> bool {
        let socket = |signal, direction| Socket {
            direction, signal, kinds: &[], also: &[], accepts: InterfaceAccepts::One,
        };
        !to.1 && graph.nodes.get(to.0).and_then(|node| node.ins.get(to.2)).is_some_and(|pin| {
            spore_checks::check_pair(socket(self.signal, Direction::Out), socket(pin.signal, Direction::In)).is_ok()
        })
    }

    pub fn check_target(
        self, drawn: &Drawn, opened: &HashSet<String>, to: Pin, language: Language,
        check: impl FnOnce(&End, &End, Option<&str>) -> Result<(), String>,
    ) -> Result<(), String> {
        if to.1 {
            return Err(WireRefusal::Direction.sentence(language));
        }
        let missing = || WireRefusal::MissingPort.sentence(language);
        let from = end(drawn, opened, self.from).ok_or_else(missing)?;
        let to = end(drawn, opened, to).ok_or_else(missing)?;
        let lifted = self.lifted.map(|index| drawn.thread_ids.get(index).map(String::as_str).ok_or_else(missing)).transpose()?;
        check(&from, &to, lifted)
    }

    pub fn release(self, graph: &Graph, to: Option<Pin>) -> Option<Drop> {
        match to {
            Some(to) if self.fits(graph, to) => {
                if let Some(thread) = self.lifted {
                    let original = graph.links.get(thread)?;
                    return (original.to != (to.0, to.2)).then_some(Drop::Reconnect { thread, to });
                }
                Some(Drop::Weave { from: self.from, to })
            }
            None => self.lifted.map(Drop::Cut),
            Some(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_kit::base::graph::{Link, Node, Pin};
    use serde_json::json;

    #[test]
    fn taking_a_pin_marks_only_compatible_inlets_and_release_names_the_edit() {
        let graph = Graph {
            nodes: vec![
                Node { outs: vec![Pin::new("number", Signal::Control), Pin::new("vote", Signal::Vote)], ..Node::default() },
                Node { ins: vec![Pin::new("number", Signal::Control), Pin::new("go", Signal::Event)], ..Node::default() },
                Node { ins: vec![Pin::new("number", Signal::Control)], ..Node::default() },
            ],
            links: vec![Link::new((0, 0), (1, 0), Signal::Control), Link::new((0, 0), (1, 0), Signal::Control)],
        };
        let from = (0, true, 0);
        let to = (2, false, 0);
        let drag = Hand::take(&graph, from).unwrap();
        assert!(drag.fits(&graph, to));
        assert!(!Hand::take(&graph, (0, true, 1)).unwrap().fits(&graph, to));
        assert!(!drag.fits(&graph, (1, false, 1)));
        assert!(!drag.fits(&graph, from));
        assert_eq!(drag.release(&graph, Some(to)), Some(Drop::Weave { from, to }));
        assert_eq!(drag.release(&graph, None), None);
        let original = (1, false, 0);
        let lifted = Hand::take(&graph, original).unwrap();
        assert_eq!(lifted.release(&graph, Some(original)), None);
        assert_eq!(lifted.release(&graph, Some((1, false, 1))), None);
        assert_eq!(lifted.release(&graph, None), Some(Drop::Cut(0)));
        let second = Hand::lift(&graph, 1).unwrap();
        assert_eq!(second.release(&graph, None), Some(Drop::Cut(1)));
        assert_eq!(second.release(&graph, Some(to)), Some(Drop::Reconnect { thread: 1, to }));
    }

    #[test]
    fn preview_and_drop_share_interface_rules_for_spores_modules_and_rigs() {
        let node = |id, kind, signal, matter| json!({
            "id": id, "label": id, "kind": kind, "family": "free", "address": id, "driver": "editor",
            "ports": [
                {"id": "in", "label": "in", "signal": signal, "dir": "in", "matter": matter},
                {"id": "out", "label": "out", "signal": signal, "dir": "out"}
            ],
            "interface": {"items": [
                {"id": "in", "label": "in", "signal": signal, "dir": "in", "accepts": "one",
                    "min": 0.0, "max": 1.0, "default": 0.5},
                {"id": "out", "label": "out", "signal": signal, "dir": "out", "accepts": "many"}
            ]}
        });
        let edge = |id, from, to| json!({
            "id": id, "from": {"spore": from, "port": "out"},
            "to": {"spore": to, "port": "in"}, "signal": "control"
        });
        let weave = serde_json::from_value(json!({
            "scope": "creator", "context": "test", "levels": [],
            "spores": [
                node("source", "spore", "control", "cyber"),
                node("loop", "rig", "control", "cyber"),
                node("free", "module", "control", "organic"),
                node("wrong", "module", "vote", "organic"),
                node("busy", "rig", "control", "organic"),
                node("feeder", "spore", "control", "organic")
            ],
            "threads": [edge("return", "loop", "source"), edge("occupied", "feeder", "busy")],
            "stubs": [], "problems": []
        })).unwrap();
        let drawn = crate::weave::graph(&weave);
        let opened = HashSet::new();
        let source = drawn.graph.node("source").unwrap();
        let hand = Hand::take(&drawn.graph, (source, true, 0)).unwrap();
        let check = |from: &End, to: &End, lifted: Option<&str>| {
            spore_checks::check_wire(&weave, from, to, |id| Some(id) == lifted)
                .map_err(|why| why.sentence(Language::English))
        };
        let targets = hand.targets(&drawn, &opened).unwrap();
        let reasons = targets.ends().map(|to| check(&targets.from, to, None).err()).collect();
        let preview = targets.preview(reasons).unwrap();
        for (id, refusal) in [
            ("free", None),
            ("loop", Some(WireRefusal::Cycle)),
            ("source", Some(WireRefusal::Occupied)),
            ("busy", Some(WireRefusal::Occupied)),
            ("wrong", Some(WireRefusal::Mismatch {
                output: spore_checks::WireKind::Signal(protocol::spore_network::Signal::Control),
                input: vec![spore_checks::WireKind::Signal(protocol::spore_network::Signal::Vote)],
            })),
        ] {
            let pin = (drawn.graph.node(id).unwrap(), false, 0);
            assert_eq!(preview.allows(pin), refusal.is_none(), "{id}");
            let mut drag = WireDrag::default();
            drag.start(Some(hand), (0., 0.));
            let drop = drag.finish_checked(&drawn, &opened, DropTarget::Pin(pin), (30., 0.), Language::English,
                |from, to, lifted| preview.check(from, to, lifted, Language::English));
            match refusal {
                Some(why) => assert_eq!(drop, Some(LetGo::Refused(why.sentence(Language::English))), "{id}"),
                None => assert_eq!(drop, Some(LetGo::Edit(WireIntent::Connect {
                    from: End { spore: "source".into(), port: "out".into() },
                    to: End { spore: id.into(), port: "in".into() },
                }))),
            }
        }
        assert!(!preview.allows(hand.from));
    }

    #[test]
    fn a_typed_drop_refuses_the_wrong_payload_and_filters_blank_canvas_choices() {
        let maker = |id, kind, dir| json!({
            "id": id, "label": id, "kind": id, "family": "free", "address": id, "driver": "editor",
            "ports": [{"id": "pore", "label": "pore", "signal": "picture", "dir": dir}],
            "interface": {"items": [{"id": "pore", "label": "pore", "signal": "picture", "dir": dir,
                "kinds": [kind], "accepts": "one"}]}
        });
        let weave = serde_json::from_value(json!({
            "scope": "creator", "context": "test", "levels": [],
            "spores": [maker("video", "video", "out"), maker("still", "still", "in"), maker("render", "video", "in")],
            "threads": [], "stubs": [], "problems": []
        })).unwrap();
        let drawn = crate::weave::graph(&weave);
        let opened = HashSet::new();
        let mut drag = WireDrag::default();
        let check = |from: &End, to: &End, lifted: Option<&str>| {
            spore_checks::check_wire(&weave, from, to, |id| Some(id) == lifted)
                .map_err(|why| why.sentence(Language::English))
        };
        let start = |drag: &mut WireDrag| drag.start(Hand::take(&drawn.graph, (0, true, 0)), (0., 0.));
        start(&mut drag);
        assert!(drag.hand().unwrap().check_target(&drawn, &opened, (2, false, 0), Language::English, check).is_ok());
        assert_eq!(
            drag.finish_checked(&drawn, &opened, DropTarget::Pin((1, false, 0)), (30., 0.), Language::English, check),
            Some(LetGo::Refused("This outlet carries video. The inlet takes still.".into())),
        );
        start(&mut drag);
        let blank = Rect { x: 0., y: 0., w: 40., h: 40. };
        let card = Rect { x: 10., y: 10., w: 10., h: 10. };
        let hits = [(blank, Hit::Canvas), (card, Hit::Node(1))];
        assert_eq!(DropTarget::at(&hits, &[], (15., 15.), None), DropTarget::Elsewhere);
        assert_eq!(DropTarget::at(&hits, &[], (50., 50.), None), DropTarget::Elsewhere);
        let at = (30., 10.);
        let wire = deck_kit::base::wire::Wire::hang(at, (38., 10.), 8.);
        assert_eq!(DropTarget::at(&hits, &[(0, wire)], at, None), DropTarget::Elsewhere);
        let target = DropTarget::at(&hits, &[(0, wire)], at, Some(0));
        let Some(LetGo::Add { from, at: placed }) =
            drag.finish_checked(&drawn, &opened, target, at, Language::English, check)
        else { panic!("blank release should offer insertions") };
        assert_eq!(placed, at);
        let candidates: Vec<_> = weave.spores.iter().map(|spore| spore_checks::Candidate::new(
            &spore.id, &spore.label, spore.family, spore.interface.as_ref().unwrap().items.clone(),
        )).collect();
        let matches = crate::menu::wire_choices(&weave, &from, &candidates).unwrap();
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].candidate.id, "render");
        assert_eq!(matches[0].inlets[0].id, "pore");

        let mut loaded = weave.clone();
        loaded.threads.push(serde_json::from_value(json!({
            "id": "changed-source", "from": from, "to": {"spore": "still", "port": "pore"}, "signal": "picture"
        })).unwrap());
        let drawn = crate::weave::graph(&loaded);
        assert_eq!(drawn.thread_ids, ["changed-source"]);
        assert_eq!(drawn.weave.threads, loaded.threads);
        assert!(drawn.weave.problems.iter().any(|problem| problem.at == "still" && problem.text.contains("takes still")));
    }
}
