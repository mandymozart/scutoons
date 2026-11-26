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

    pub fn fits(self, graph: &Graph, to: Pin) -> bool {
        !to.1 && graph.nodes.get(to.0).and_then(|node| node.ins.get(to.2))
            .is_some_and(|pin| self.signal.feeds(pin.signal))
    }

    pub fn release(self, graph: &Graph, to: Option<Pin>) -> Option<Drop> {
        match to {
            Some(to) if self.fits(graph, to) => {
                if self.lifted.is_some_and(|i| graph.links[i].to == (to.0, to.2)) { return None; }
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
            links: vec![Link::new((0, 0), (1, 0), Signal::Vote)],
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
    }
}
