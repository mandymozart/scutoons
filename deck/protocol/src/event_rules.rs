//! The event rules every canvas shares (#1193): which ends one fired outlet reaches,
//! the one hop backstop, and the trail that stops a delivered event loop.

use std::collections::{HashSet, VecDeque};
use std::hash::Hash;

use serde::{Deserialize, Serialize};

use crate::spore_network::{Direction, End, Signal, Spore, Weave};

/// The backstop for one event travelling through a weave. The trail stops ordinary
/// loops before this; the cap only keeps a pathological or cross-canvas delivery finite.
pub const MAX_HOPS: u32 = 16;

/// Whether one more ordinary delivery fits within the current hop budget.
pub fn can_deliver(hops: u32) -> bool {
    hops < MAX_HOPS
}

/// The kind string of a condition spore (#1199): an expression — OSCT's `when` — that
/// decides whether an event goes on. The story projector registers the spore (deck-spores
/// `builtin`); the walker matches the string here, this crate's one copy.
pub const CONDITION: &str = "condition";

/// The kind string of a loop spore (#1198): the one way to loop on purpose. An end reached through it is not
/// stopped by the trail; the loop counts its own passes and stops at its rounds.
pub const LOOP: &str = "loop";

/// An end a fired outlet reaches, the thread that lands on it (the wire a canvas shows, #1197), the loop
/// spore it was reached through last (the nearest one on the way), and every loop spore on that way,
/// outermost first.
#[derive(Debug, Clone, PartialEq)]
pub struct Reached {
    pub end: End,
    pub thread: String,
    pub via: Option<String>,
    pub through: Vec<String>,
}

/// A condition that kept the event from an end, and the loop spores the event passed on its way to it
/// (outermost first): the exact path a per-path end of a running loop reads (#1198 unit 4).
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub spore: String,
    pub through: Vec<String>,
}

/// One walk's answer: the ends the event reaches, and the conditions it was refused at.
#[derive(Debug, Default, PartialEq)]
pub struct Walk {
    pub reached: Vec<Reached>,
    pub refused: Vec<Refused>,
}

/// Every inlet end a fired outlet reaches, in the weave's thread order, each end once.
/// A condition spore on the way passes unread: the value-opaque shape a warning walk
/// (#1197) sees, whatever its expression says.
pub fn ends_reached(weave: &Weave, fire: &End) -> Vec<End> {
    ends_reached_with(weave, fire, |_| true)
}

/// [`ends_reached`] with the condition spores on the way decided by `passes`: a thread
/// reaching a condition spore's event inlet continues through that spore's event outlets
/// while the callback holds, and stops there when it does not — a refused end is simply
/// not reached (#1199's stop). A loop spore (#1198) always passes; see [`walk_with`].
pub fn ends_reached_with(
    weave: &Weave,
    fire: &End,
    passes: impl FnMut(&Spore) -> bool,
) -> Vec<End> {
    walk_with(weave, fire, passes).reached.into_iter().map(|reached| reached.end).collect()
}

/// [`ends_reached_with`], each end with the loop spore it was reached through.
pub fn reached_with(
    weave: &Weave,
    fire: &End,
    passes: impl FnMut(&Spore) -> bool,
) -> Vec<Reached> {
    walk_with(weave, fire, passes).reached
}

/// [`ends_reached_with`] with the whole answer: the ends reached and the conditions that kept the
/// event out, each with the loop spores on its exact path (#1198 unit 4). Each gate spore threads
/// once, so a loop stays finite; `MAX_HOPS` caps a pathological chain.
pub fn walk_with(
    weave: &Weave,
    fire: &End,
    mut passes: impl FnMut(&Spore) -> bool,
) -> Walk {
    let mut walk = Walk::default();
    let mut outlets = VecDeque::from([(fire.clone(), Vec::<String>::new())]);
    let mut threaded = HashSet::new();
    while let Some((outlet, through)) = outlets.pop_front() {
        for thread in &weave.threads {
            if thread.from != outlet || walk.reached.iter().any(|reached| reached.end == thread.to) {
                continue;
            }
            let Some(spore) = gate_inlet(weave, &thread.to) else {
                walk.reached.push(Reached {
                    end: thread.to.clone(),
                    thread: thread.id.clone(),
                    via: through.last().cloned(),
                    through: through.clone(),
                });
                continue;
            };
            if spore.kind == CONDITION && !passes(spore) {
                if !walk.refused.iter().any(|refused| refused.spore == spore.id) {
                    walk.refused.push(Refused { spore: spore.id.clone(), through: through.clone() });
                }
                continue;
            }
            let next = if spore.kind == LOOP {
                let mut chain = through.clone();
                chain.push(spore.id.clone());
                chain
            } else {
                through.clone()
            };
            if threaded.len() < MAX_HOPS as usize && threaded.insert(spore.id.clone()) {
                for port in spore.ports.iter().filter(|port| port.signal == Signal::Event && port.dir == Direction::Out) {
                    outlets.push_back((End { spore: spore.id.clone(), port: port.id.clone() }, next.clone()));
                }
            }
        }
    }
    walk
}

/// The condition or loop spore `end` sits on, when `end` is that spore's event inlet.
fn gate_inlet<'a>(weave: &'a Weave, end: &End) -> Option<&'a Spore> {
    let spore = weave.spores.iter().find(|spore| spore.id == end.spore)?;
    let is_event_inlet = spore.ports.iter().any(|port| {
        port.id == end.port && port.signal == Signal::Event && port.dir == Direction::In
    });
    (matches!(spore.kind.as_str(), CONDITION | LOOP) && is_event_inlet).then_some(spore)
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

    /// What tells this end from every other on the same deck: hashed with the deck's name when the trail
    /// leaves for another deck (`Trail::leaving`), so the names stay home. The spore by default.
    fn identity(&self) -> String {
        self.spore().to_string()
    }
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
    /// How often each loop spore (#1198), named by the canvas that holds it, let this chain through.
    #[serde(default)]
    rounds: Vec<(String, u32)>,
    /// The part of the chain that ran on other decks (#1194): opaque ids (`opaque`) of the ends fired there, and of
    /// the loop rounds counted there. The ids tell nobody which canvas or spore they were; they only compare.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    far: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    far_rounds: Vec<(String, u32)>,
    /// The deck this trail runs on (the name its ids are made with) and the far address the chain arrived by.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    home: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    came_by: Option<String>,
}

impl<T> Default for Trail<T> {
    fn default() -> Self {
        Self { ends: Vec::new(), rounds: Vec::new(), far: Vec::new(), far_rounds: Vec::new(), home: String::new(), came_by: None }
    }
}

/// The opaque id of a thing on `deck` (FNV-1a, 64 bits, hex): a trail crossing to another deck carries these instead
/// of the canvas and spore names, so a stranger's deck can only ask "did this exact end already fire".
pub fn opaque(deck: &str, what: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in deck.bytes().chain([0]).chain(what.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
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

    /// How many rounds the loop `key` has let this chain through, on this deck and on the others before.
    pub fn rounds(&self, key: &str) -> u32 {
        let here = self.rounds.iter().find(|(known, _)| known == key).map_or(0, |(_, count)| *count);
        let id = opaque(&self.home, key);
        here + self.far_rounds.iter().find(|(known, _)| *known == id).map_or(0, |(_, count)| *count)
    }

    /// The chain as another deck gets it (#1194): the ids of every end it fired, here and before, and of its loop
    /// rounds, all made with `deck`'s name. Nothing readable leaves.
    pub fn leaving(&self, deck: &str) -> (Vec<String>, Vec<(String, u32)>)
    where
        T: TrailEnd,
    {
        let mut ids = self.far.clone();
        for end in &self.ends {
            let id = opaque(deck, &end.identity());
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        let mut rounds = self.far_rounds.clone();
        for (key, count) in &self.rounds {
            let id = opaque(deck, key);
            match rounds.iter_mut().find(|(known, _)| *known == id) {
                Some((_, total)) => *total += count,
                None => rounds.push((id, *count)),
            }
        }
        (ids, rounds)
    }

    /// A chain that arrived on `deck` by the far address `came_by` (#1194): what the other decks fired is only ids.
    pub fn arrived(deck: &str, came_by: &str, ids: Vec<String>, rounds: Vec<(String, u32)>) -> Self {
        Self { far: ids, far_rounds: rounds, home: deck.to_string(), came_by: Some(came_by.to_string()), ..Self::default() }
    }

    /// The far address this chain arrived by, if it came from another deck.
    pub fn came_by(&self) -> Option<&str> {
        self.came_by.as_deref()
    }

    /// Count one more round through the loop `key`.
    pub fn count_round(&mut self, key: &str) {
        match self.rounds.iter_mut().find(|(known, _)| known == key) {
            Some((_, count)) => *count += 1,
            None => self.rounds.push((key.to_string(), 1)),
        }
    }
}

impl<T: PartialEq + TrailEnd> Trail<T> {
    /// True when this exact wire end already fired on the trail: on this deck, or, by its id, on one before.
    pub fn fires(&self, end: &T) -> bool {
        self.ends.contains(end) || (!self.far.is_empty() && self.far.contains(&opaque(&self.home, &end.identity())))
    }
}

/// The sentence shown when `end` would close the trail's loop.
pub fn stopped_sentence<T: TrailEnd + PartialEq>(trail: &Trail<T>, end: &T) -> String {
    let Some(start) = trail.ends.iter().position(|fired| fired == end) else {
        // the end fired on another deck before this one: only its far address is named
        return format!(
            "stopped, this would run {} again: a loop through {}",
            end.spore(),
            trail.came_by().unwrap_or("another deck")
        );
    };
    let mut path: Vec<&str> = trail.ends[start..].iter().map(TrailEnd::spore).collect();
    path.push(end.spore());
    format!(
        "stopped, this would run {} again: {}",
        end.spore(),
        path.join(" > ")
    )
}

/// The sentence shown on an end a loop spore kept the chain from: it ran all its rounds.
pub fn loop_sentence(spore: &str, rounds: u32) -> String {
    format!("stopped, {spore} ran its {rounds} rounds")
}

/// The sentence shown on an end a loop spore kept the chain from because it was stopped by hand.
pub fn loop_stopped_sentence(spore: &str) -> String {
    format!("stopped, {spore} was stopped by hand")
}

/// The sentence shown on an end a loop spore kept the chain from because its chain holds a paid spore
/// (#1147): a paid spore inside a loop is refused, never cleared per round (#1198 unit 4).
pub fn paid_loop_sentence(spore: &str, paid: &str) -> String {
    format!("stopped, {spore} holds the paid spore {paid}: refused, not cleared per round")
}

/// The rounds a loop spore's outlet text sets: a number, or `None` for a loop without an end.
pub fn loop_rounds(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

/// The sentence shown on an end a condition spore kept the event from: its expression does not hold.
pub fn condition_sentence(spore: &str, expression: &str) -> String {
    format!("stopped, {spore} does not hold: {expression}")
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
            clearance: None,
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
            toons: None,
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

    /// The condition spore `K` (family `rule`, one event inlet, one event outlet).
    fn condition(id: &str) -> Spore {
        let mut spore = spore(
            id,
            Family::Rule,
            vec![port("in", Direction::In), port("out", Direction::Out)],
        );
        spore.kind = CONDITION.into();
        spore
    }

    /// A weave whose event `A` can reach `B` through the condition `K`, in the given thread order.
    fn weave_through(threads: Vec<Thread>) -> Weave {
        Weave {
            scope: Scope::Story,
            toons: None,
            context: "chapter:test/1".into(),
            levels: vec![],
            spores: vec![
                spore("A", Family::Event, vec![port("fired", Direction::Out)]),
                condition("K"),
                spore("B", Family::Action, vec![port("in", Direction::In)]),
            ],
            threads,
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
    fn a_thread_through_a_passing_condition_reaches_the_far_end() {
        let weave = weave_through(vec![
            thread("a-k", end("A", "fired"), end("K", "in")),
            thread("k-b", end("K", "out"), end("B", "in")),
        ]);
        let mut asked = 0;
        let ends = ends_reached_with(&weave, &end("A", "fired"), |spore| {
            asked += 1;
            assert_eq!(spore.id, "K");
            true
        });
        assert_eq!(ends, vec![end("B", "in")]);
        assert_eq!(asked, 1);
        // The plain walk threads through unread: the value-opaque shape (#1197).
        assert_eq!(
            ends_reached(&weave, &end("A", "fired")),
            vec![end("B", "in")]
        );
    }

    #[test]
    fn a_refusing_condition_reaches_no_end() {
        let weave = weave_through(vec![
            thread("a-k", end("A", "fired"), end("K", "in")),
            thread("k-b", end("K", "out"), end("B", "in")),
        ]);
        assert!(ends_reached_with(&weave, &end("A", "fired"), |_| false).is_empty());
    }

    /// The loop spore `L` (family `rule`, one event inlet, one event outlet).
    fn loop_spore(id: &str) -> Spore {
        let mut spore = spore(
            id,
            Family::Rule,
            vec![port("in", Direction::In), port("out", Direction::Out)],
        );
        spore.kind = LOOP.into();
        spore
    }

    /// `A` fires through the loop `L`, then the condition `K`, to `B`.
    fn weave_loop_through() -> Weave {
        Weave {
            scope: Scope::Story,
            toons: None,
            context: "chapter:test/1".into(),
            levels: vec![],
            spores: vec![
                spore("A", Family::Event, vec![port("fired", Direction::Out)]),
                loop_spore("L"),
                condition("K"),
                spore("B", Family::Action, vec![port("in", Direction::In)]),
            ],
            threads: vec![
                thread("a-l", end("A", "fired"), end("L", "in")),
                thread("l-k", end("L", "out"), end("K", "in")),
                thread("k-b", end("K", "out"), end("B", "in")),
            ],
            stubs: vec![],
            problems: vec![],
            canvas: None,
            home: None,
        }
    }

    #[test]
    fn a_walk_names_every_loop_on_the_path_and_the_condition_it_was_refused_at() {
        let weave = weave_loop_through();
        let passed = walk_with(&weave, &end("A", "fired"), |_| true);
        assert_eq!(passed.reached.len(), 1);
        assert_eq!(passed.reached[0].end, end("B", "in"));
        assert_eq!(passed.reached[0].via.as_deref(), Some("L"));
        assert_eq!(passed.reached[0].through, vec!["L".to_string()]);
        assert!(passed.refused.is_empty());
        let refused = walk_with(&weave, &end("A", "fired"), |_| false);
        assert!(refused.reached.is_empty());
        assert_eq!(refused.refused.len(), 1);
        assert_eq!(refused.refused[0].spore, "K");
        assert_eq!(refused.refused[0].through, vec!["L".to_string()]);
    }

    #[test]
    fn a_condition_looped_back_into_itself_threads_once() {
        let weave = weave_through(vec![
            thread("a-k", end("A", "fired"), end("K", "in")),
            thread("k-k", end("K", "out"), end("K", "in")),
            thread("k-b", end("K", "out"), end("B", "in")),
        ]);
        assert_eq!(
            ends_reached_with(&weave, &end("A", "fired"), |_| true),
            vec![end("B", "in")]
        );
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

    #[test]
    fn a_trail_crossing_decks_carries_only_ids_and_still_closes_the_loop() {
        let mut here: Trail = Trail::new();
        here.push(end("A", "fired"));
        here.count_round("slot/loop");
        let (ids, rounds) = here.leaving("left");
        assert!(ids.iter().all(|id| id.len() == 16 && !id.contains('A')), "{ids:?}");
        assert!(rounds.iter().all(|(id, _)| id.len() == 16), "{rounds:?}");
        // the other deck adds its own end and sends the chain home again
        let mut there: Trail = Trail::arrived("right", "deck:left/story:x/s/r#done", ids, rounds);
        there.push(end("B", "in"));
        assert!(!there.fires(&end("A", "fired")), "an id made on the left is no end of the right");
        let (ids, rounds) = there.leaving("right");
        let back: Trail = Trail::arrived("left", "deck:right/story:x/s/r#done", ids, rounds);
        assert!(back.fires(&end("A", "fired")), "home again, the end that fired before is known by its id");
        assert!(!back.fires(&end("B", "in")), "the right's end is a stranger's id here");
        assert_eq!(back.rounds("slot/loop"), 1, "the rounds counted before the crossing still count");
        assert!(stopped_sentence(&back, &end("A", "fired")).contains("a loop through deck:right/story:x/s/r#done"));
    }
}
