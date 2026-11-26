use deck_kit::base::{graph::Graph, signal::Signal};

type Pin = (usize, bool, usize);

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
    Connect { from: protocol::spore_network::End, to: protocol::spore_network::End },
    Cut { thread: String },
    Reconnect { thread: String, to: protocol::spore_network::End },
}

impl Drop {
    pub fn intent(self, drawn: &crate::weave::Drawn, opened: &std::collections::HashSet<String>) -> Option<WireIntent> {
        use protocol::spore_network::{Direction, End};
        let end = |pin: Pin| {
            let id = &drawn.graph.nodes.get(pin.0)?.id;
            let spore = drawn.weave.spores.iter().find(|spore| &spore.id == id)?;
            let side = if pin.1 { Direction::Out } else { Direction::In };
            let port = crate::weave::visible_ports(&drawn.weave, spore, opened.contains(id))
                .filter(|port| port.dir == side).nth(pin.2)?;
            Some(End { spore: id.clone(), port: port.id.clone() })
        };
        let thread_id = |index| drawn.thread_ids.get(index).cloned();
        Some(match self {
            Self::Weave { from, to } => WireIntent::Connect { from: end(from)?, to: end(to)? },
            Self::Cut(index) => WireIntent::Cut { thread: thread_id(index)? },
            Self::Reconnect { thread, to } => WireIntent::Reconnect { thread: thread_id(thread)?, to: end(to)? },
        })
    }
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
        let closest = wires.iter().map(|(index, wire)| (*index, deck_kit::base::canvas::to_line(&wire.points(), at)))
            .filter(|(_, distance)| *distance < 5.0).min_by(|a,b| a.1.total_cmp(&b.1));
        let Some(hand) = closest.and_then(|(index, _)| Hand::lift(graph, index)) else { return false };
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
        let (hand, from) = self.held.take()?;
        if (at.0 - from.0).hypot(at.1 - from.1) < crate::pick::DRAG {
            return None;
        }
        hand.release(graph, pin)
    }
}

impl Hand {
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
        !to.1 && graph.nodes.get(to.0).and_then(|node| node.ins.get(to.2))
            .is_some_and(|pin| self.signal.feeds(pin.signal))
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

    #[test]
    fn taking_a_pin_marks_only_compatible_inlets_and_release_names_the_edit() {
        let graph = Graph {
            nodes: vec![
                Node { outs: vec![Pin::new("vote", Signal::Vote)], ..Node::default() },
                Node { ins: vec![Pin::new("number", Signal::Control), Pin::new("go", Signal::Event)], ..Node::default() },
                Node { ins: vec![Pin::new("number", Signal::Control)], ..Node::default() },
            ],
            links: vec![Link::new((0, 0), (1, 0), Signal::Vote), Link::new((0, 0), (1, 0), Signal::Vote)],
        };
        let from = (0, true, 0);
        let to = (2, false, 0);
        let drag = Hand::take(&graph, from).unwrap();
        assert!(drag.fits(&graph, to));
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
}
