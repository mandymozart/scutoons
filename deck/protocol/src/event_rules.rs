//! The event rules every canvas shares (#1193): which ends one fired outlet reaches,
//! the one hop backstop, and the trail that stops a delivered event loop.

use std::collections::HashSet;
use std::hash::Hash;

use serde::{Deserialize, Serialize};

use crate::spore_network::{End, Weave};

/// The backstop for one event travelling through a weave. The trail stops ordinary
/// loops before this; the cap only keeps a pathological or cross-canvas delivery finite.
pub const MAX_HOPS: u32 = 16;

/// Every inlet end a fired outlet reaches, in the weave's thread order, each end once.
pub fn ends_reached(weave: &Weave, fire: &End) -> Vec<End> {
    let mut ends = Vec::new();
    for thread in &weave.threads {
        if &thread.from == fire && !ends.contains(&thread.to) {
            ends.push(thread.to.clone());
        }
    }
    ends
}

/// Whether `to` is reachable from `from` through the edges `next` answers for one node.
/// The caller owns the edge rule: wire checks pass the local typed threads, a lifecycle or
/// live graph passes only the edge kinds that close its loops. The walk itself lives here once.
pub fn reach<N, I>(from: &N, to: &N, mut next: impl FnMut(&N) -> I) -> bool
where
    N: Eq + Hash + Clone,
    I: IntoIterator<Item = N>,
{
    if from == to {
        return true;
    }
    let mut todo = vec![from.clone()];
    let mut visited = HashSet::new();
    while let Some(node) = todo.pop() {
        if node == *to {
            return true;
        }
        if visited.insert(node.clone()) {
            todo.extend(next(&node));
        }
    }
    false
}

/// What one entry on a trail names in the stopped sentence. A canvas whose wire end needs
/// more context than the `End` itself (a story canvas in its slot, a far canvas) carries its
/// own entry type and answers its spore's name here.
pub trait TrailEnd {
    fn spore(&self) -> &str;
}

impl TrailEnd for End {
    fn spore(&self) -> &str {
        &self.spore
    }
}

/// The ordered wire ends a delivered event has already fired. The plain trail stores `End`;
/// a cross-canvas delivery stores its slot-qualified end type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Trail<T = End> {
    ends: Vec<T>,
}

impl<T> Default for Trail<T> {
    fn default() -> Self {
        Self { ends: Vec::new() }
    }
}

impl<T> Trail<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record one fired wire end.
    pub fn push(&mut self, end: T) {
        self.ends.push(end);
    }

    /// The recorded ends, oldest first.
    pub fn ends(&self) -> &[T] {
        &self.ends
    }
}

impl<T: PartialEq> Trail<T> {
    /// True when this exact wire end already fired on the trail.
    pub fn fires(&self, end: &T) -> bool {
        self.ends.contains(end)
    }
}

/// The sentence shown when `end` would close the trail's loop.
pub fn stopped_sentence<T: TrailEnd + PartialEq>(trail: &Trail<T>, end: &T) -> String {
    let start = trail
        .ends
        .iter()
        .position(|fired| fired == end)
        .unwrap_or(0);
    let mut path: Vec<&str> = trail.ends[start..].iter().map(TrailEnd::spore).collect();
    path.push(end.spore());
    format!(
        "stopped, this would run {} again: {}",
        end.spore(),
        path.join(" > ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spore_network::{
        Direction, Driver, Family, Port, Scope, Signal, Spore, Thread, Transport, Weave,
    };

    fn end(spore: &str, port: &str) -> End {
        End {
            spore: spore.into(),
            port: port.into(),
        }
    }

    fn port(id: &str, direction: Direction) -> Port {
        Port {
            id: id.into(),
            label: id.into(),
            signal: Signal::Event,
            dir: direction,
            many: None,
            hidden: None,
            matter: None,
        }
    }

    fn spore(id: &str, family: Family, ports: Vec<Port>) -> Spore {
        Spore {
            id: id.into(),
            kind: "test".into(),
            family,
            label: id.into(),
            detail: None,
            address: format!("test:{id}"),
            driver: Driver::Editor,
            interface: None,
            faces: None,
            ports,
            enter: None,
            can_open_editor: None,
            picture: None,
            home: None,
        }
    }

    fn thread(id: &str, from: End, to: End) -> Thread {
        Thread {
            id: id.into(),
            from,
            to,
            signal: Signal::Event,
            label: None,
            home: None,
            crosses: Some(Transport::Same),
            count: None,
        }
    }

    /// A small weave: one event outlet wired to two inlets, with a duplicate end on a second thread.
    fn weave() -> Weave {
        let fire = end("A", "fired");
        let b = end("B", "in");
        let c = end("C", "in");
        Weave {
            scope: Scope::Story,
            context: "chapter:test/1".into(),
            levels: vec![],
            spores: vec![
                spore("A", Family::Event, vec![port("fired", Direction::Out)]),
                spore("B", Family::Action, vec![port("in", Direction::In)]),
                spore("C", Family::Action, vec![port("in", Direction::In)]),
            ],
            threads: vec![
                thread("a-b", fire.clone(), b.clone()),
                thread("a-c", fire.clone(), c.clone()),
                thread("a-b-again", fire, b),
            ],
            stubs: vec![],
            problems: vec![],
            canvas: None,
            home: None,
        }
    }

    #[test]
    fn the_hop_backstop_is_sixteen() {
        assert_eq!(MAX_HOPS, 16);
    }

    #[test]
    fn every_wire_end_is_reached_once_in_weave_order() {
        let ends = ends_reached(&weave(), &end("A", "fired"));
        assert_eq!(ends, vec![end("B", "in"), end("C", "in")]);
    }

    #[test]
    fn an_unwired_outlet_reaches_no_end() {
        assert!(ends_reached(&weave(), &end("A", "other")).is_empty());
    }

    #[test]
    fn the_shared_walk_follows_the_callers_edges() {
        use std::collections::HashMap;

        let mut edges = HashMap::new();
        edges.insert("a", vec!["b", "c"]);
        edges.insert("c", vec!["d"]);
        assert!(reach(&"a", &"d", |node| {
            edges.get(*node).into_iter().flatten().copied()
        }));
        assert!(!reach(&"a", &"x", |node| {
            edges.get(*node).into_iter().flatten().copied()
        }));
    }

    #[test]
    fn the_shared_walk_visits_a_loop_once() {
        let edges = [("a", "b"), ("b", "a")];
        assert!(reach(&"a", &"b", |node| {
            edges
                .iter()
                .filter(|edge| edge.0 == *node)
                .map(|edge| edge.1)
                .collect::<Vec<_>>()
        }));
        assert!(!reach(&"a", &"c", |node| {
            edges
                .iter()
                .filter(|edge| edge.0 == *node)
                .map(|edge| edge.1)
                .collect::<Vec<_>>()
        }));
    }

    #[test]
    fn a_trail_remembers_exact_wire_ends() {
        let mut trail = Trail::new();
        trail.push(end("A", "in"));
        assert!(trail.fires(&end("A", "in")));
        assert!(!trail.fires(&end("A", "other")));
        assert!(!trail.fires(&end("B", "in")));
        assert_eq!(trail.ends(), &[end("A", "in")]);
    }

    #[test]
    fn the_stopped_sentence_names_the_loop() {
        let mut trail = Trail::new();
        trail.push(end("A", "in"));
        trail.push(end("B", "in"));
        assert_eq!(
            stopped_sentence(&trail, &end("A", "in")),
            "stopped, this would run A again: A > B > A"
        );
    }

    #[derive(Debug, Clone, PartialEq)]
    struct SlotEnd {
        slot: &'static str,
        end: End,
    }

    impl TrailEnd for SlotEnd {
        fn spore(&self) -> &str {
            self.end.spore.as_str()
        }
    }

    #[test]
    fn the_same_end_in_another_slot_is_not_the_trails_end() {
        let one = SlotEnd {
            slot: "one",
            end: end("A", "in"),
        };
        let two = SlotEnd {
            slot: "two",
            end: end("A", "in"),
        };
        let mut trail = Trail::new();
        trail.push(one.clone());
        assert!(trail.fires(&one));
        assert!(!trail.fires(&two));
    }
}
