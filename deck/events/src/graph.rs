//! The event graph (research/EVENTS.md §4, §15): generators joined output → input. Once per window `run` asks every
//! generator in topological order and hands each one's events to its consumers. Loops are possible and bounded:
//! - a loop without a **delayed** edge is refused when the graph is built (like graph.rs refuses cycles); a delayed
//!   edge delivers in the next window, so a loop runs at most once per window
//! - each edge carries at most EDGE_CAP events a window; the rest is dropped and counted (`Stats::capped`)
//! - every event counts its hops; past MAX_HOPS it is dropped and counted (`Stats::hops`) – this also ends loops that
//!   leave the deck and come back (through the relay)
//!
//! External triggers (a story event, a relay cue, a MIDI key – the adapters) come in with `inject` for the next run.
use crate::event::Event;
use crate::generator::{Generator, Inbox, Outbox, Span};
use protocol::event_rules;
use std::fmt;

/// events an edge carries per window at most
pub const EDGE_CAP: usize = 256;
/// edges an event may cross: the one shared backstop, stored in the event's compact hop count
pub const MAX_HOPS: u8 = {
    assert!(event_rules::MAX_HOPS <= u8::MAX as u32);
    event_rules::MAX_HOPS as u8
};
/// external events waiting for the next run at most (more are dropped and counted)
pub const INJECT_CAP: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edge {
    pub from: (usize, usize),
    pub to: (usize, usize),
    pub delayed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphError {
    NoNode(usize),
    NoPort { node: usize, port: String, input: bool },
    /// nodes on a loop without a delayed edge
    Cycle(Vec<usize>),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphError::NoNode(n) => write!(f, "no node {n}"),
            GraphError::NoPort { node, port, input } => {
                write!(f, "node {node} has no {} '{port}'", if *input { "input" } else { "output" })
            }
            GraphError::Cycle(nodes) => write!(f, "a loop without a delayed edge through nodes {nodes:?} – mark one edge delayed"),
        }
    }
}

impl std::error::Error for GraphError {}

/// dropped events since the last `take_stats` (the HUD shows them like dropouts)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Stats {
    /// over an edge's or an output's cap
    pub capped: u64,
    /// past MAX_HOPS
    pub hops: u64,
    /// refused at the edge: a compound event or a payload where a reference belongs (route.rs)
    pub refused: u64,
}

#[derive(Default)]
pub struct EventGraph {
    nodes: Vec<Box<dyn Generator>>,
    edges: Vec<Edge>,
    order: Vec<usize>,
    dirty: bool,
    inboxes: Vec<Vec<Vec<Event>>>,
    outboxes: Vec<Outbox>,
    /// per edge: delayed events for this run, and the ones collected for the next
    pending: Vec<Vec<Event>>,
    next: Vec<Vec<Event>>,
    injected: Vec<(usize, usize, Event, bool)>,
    // Tagged starts delivered to a generator or refused before it ran, since the last receipt.
    starts: (usize, usize),
    stats: Stats,
}

impl EventGraph {
    pub fn new() -> EventGraph {
        EventGraph { injected: Vec::with_capacity(INJECT_CAP), ..EventGraph::default() }
    }

    pub fn add(&mut self, g: impl Generator + 'static) -> usize {
        self.add_boxed(Box::new(g))
    }

    /// `add` for a generator built at run time (patch.rs)
    pub fn add_boxed(&mut self, g: Box<dyn Generator>) -> usize {
        let p = g.ports();
        // every buffer at its cap up front: a run never allocates (the audio thread may run a graph)
        self.inboxes.push((0..p.ins.len()).map(|_| Vec::with_capacity(EDGE_CAP)).collect());
        self.outboxes.push(Outbox::new(p.outs.len(), EDGE_CAP));
        self.nodes.push(g);
        self.dirty = true;
        self.nodes.len() - 1
    }

    fn port(&self, node: usize, name: &str, input: bool) -> Result<usize, GraphError> {
        let g = self.nodes.get(node).ok_or(GraphError::NoNode(node))?;
        let p = g.ports();
        let list = if input { p.ins } else { p.outs };
        list.iter().position(|n| *n == name).ok_or_else(|| GraphError::NoPort { node, port: name.into(), input })
    }

    /// join `from`'s output to `to`'s input; `delayed` = delivered in the next window (a loop needs one)
    pub fn connect(&mut self, from: (usize, &str), to: (usize, &str), delayed: bool) -> Result<(), GraphError> {
        let f = self.port(from.0, from.1, false)?;
        let t = self.port(to.0, to.1, true)?;
        self.edges.push(Edge { from: (from.0, f), to: (to.0, t), delayed });
        self.pending.push(Vec::with_capacity(EDGE_CAP));
        self.next.push(Vec::with_capacity(EDGE_CAP));
        self.dirty = true;
        Ok(())
    }

    /// The edges that run in their window. A delayed edge is the live graph's allowed loop edge, so it
    /// is not part of the loop question asked here.
    fn zero_delay_edges(&self) -> impl Iterator<Item = &Edge> + '_ {
        self.edges.iter().filter(|e| !e.delayed)
    }

    /// The nodes `node` reaches through one zero-delay edge.
    fn zero_delay_targets(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        self.zero_delay_edges().filter(move |e| e.from.0 == node).map(|e| e.to.0)
    }

    /// Whether `node` is on a loop no delayed edge interrupts, through the shared reachability walk.
    fn closes_zero_delay_loop(&self, node: usize) -> bool {
        self.zero_delay_targets(node)
            .any(|target| event_rules::reach(&target, &node, |from| self.zero_delay_targets(*from)))
    }

    /// The order to run in (Kahn's algorithm over the edges that aren't delayed); the loop question
    /// itself is the shared event-rules walk.
    pub fn build(&mut self) -> Result<(), GraphError> {
        let n = self.nodes.len();
        let cycle: Vec<usize> = (0..n).filter(|&i| self.closes_zero_delay_loop(i)).collect();
        if !cycle.is_empty() {
            return Err(GraphError::Cycle(cycle));
        }
        let mut indeg = vec![0usize; n];
        for e in self.zero_delay_edges() {
            indeg[e.to.0] += 1;
        }
        let mut ready: Vec<usize> = (0..n).filter(|&i| indeg[i] == 0).collect();
        ready.reverse();
        let mut order = Vec::with_capacity(n);
        while let Some(i) = ready.pop() {
            order.push(i);
            for e in self.zero_delay_edges().filter(|e| e.from.0 == i) {
                indeg[e.to.0] -= 1;
                if indeg[e.to.0] == 0 {
                    ready.push(e.to.0);
                }
            }
        }
        debug_assert_eq!(order.len(), n, "the shared walk refused every zero-delay loop");
        self.order = order;
        self.dirty = false;
        Ok(())
    }

    /// an external event (an adapter's) for `node`'s input in the next run
    pub fn inject(&mut self, node: usize, port: &str, e: Event) -> Result<(), GraphError> {
        let p = self.input(node, port)?;
        self.inject_at(node, p, e);
        Ok(())
    }

    /// `node`'s input `name` as an index – looked up once at load, then `inject_at` per event
    pub fn input(&self, node: usize, name: &str) -> Result<usize, GraphError> {
        self.port(node, name, true)
    }

    /// `inject` by index (from `input`): no string compare on the hot path; past INJECT_CAP (or to a port that doesn't
    /// exist) the event is counted and dropped. Never allocates (the queue is reserved); an event with children would free them when dropped – the
    /// dispatcher refuses those (route.rs).
    pub fn inject_at(&mut self, node: usize, port: usize, e: Event) {
        self.queue(node, port, e, false);
    }

    /// Tag an authored start so its host can report actual generator input delivery after run().
    pub fn start_at(&mut self, node: usize, port: usize, e: Event) {
        self.queue(node, port, e, true);
    }

    /// (Delivered, refused) since the last sound window. Ordinary injected events never enter this receipt.
    pub fn take_starts(&mut self) -> (usize, usize) {
        std::mem::take(&mut self.starts)
    }

    fn queue(&mut self, node: usize, port: usize, e: Event, start: bool) {
        if self.injected.len() < INJECT_CAP && self.inboxes.get(node).is_some_and(|i| port < i.len()) {
            self.injected.push((node, port, e, start));
        } else {
            self.stats.capped += 1;
            self.starts.1 += usize::from(start);
        }
    }

    /// One window: deliver the delayed and injected events, ask every generator in order, pass its events on.
    pub fn run(&mut self, span: &Span) -> Result<(), GraphError> {
        if self.dirty {
            self.build()?;
        }
        for ports in &mut self.inboxes {
            for p in ports {
                p.clear();
            }
        }
        for (i, evs) in self.pending.iter_mut().enumerate() {
            let (n, p) = self.edges[i].to;
            let room = EDGE_CAP.saturating_sub(self.inboxes[n][p].len());
            self.stats.capped += evs.len().saturating_sub(room) as u64;
            self.inboxes[n][p].extend(evs.drain(..).take(room));
        }
        for (n, p, e, start) in self.injected.drain(..) {
            if self.inboxes[n][p].len() < EDGE_CAP {
                self.inboxes[n][p].push(e);
                self.starts.0 += usize::from(start);
            } else {
                self.stats.capped += 1;
                self.starts.1 += usize::from(start);
            }
        }
        for k in 0..self.order.len() {
            let n = self.order[k];
            for p in &mut self.inboxes[n] {
                // unstable: no buffer (a stable sort allocates); equal starts keep a deterministic order all the same
                p.sort_unstable_by(|a, b| a.frame(span.tempo, span.from_frame).total_cmp(&b.frame(span.tempo, span.from_frame)));
            }
            let out = &mut self.outboxes[n];
            out.clear();
            self.nodes[n].query(span, &Inbox { ports: &self.inboxes[n] }, out);
            self.stats.capped += std::mem::take(&mut out.dropped);
            for (ei, e) in self.edges.iter().enumerate().filter(|(_, e)| e.from.0 == n) {
                let mut sent = 0;
                for ev in self.outboxes[n].port(e.from.1) {
                    if !event_rules::can_deliver(u32::from(ev.hops)) {
                        self.stats.hops += 1;
                        continue;
                    }
                    if sent == EDGE_CAP {
                        self.stats.capped += 1;
                        continue;
                    }
                    let target = if e.delayed { &mut self.next[ei] } else { &mut self.inboxes[e.to.0][e.to.1] };
                    if target.len() == EDGE_CAP {
                        // several edges into one input: its buffer is full
                        self.stats.capped += 1;
                        continue;
                    }
                    sent += 1;
                    let mut c = ev.clone();
                    c.hops += 1;
                    target.push(c);
                }
            }
        }
        std::mem::swap(&mut self.pending, &mut self.next);
        Ok(())
    }

    /// set `node`'s param `name`'s index once (`param`), then `set` it as often as needed (a knob, per block)
    pub fn param(&self, node: usize, name: &str) -> Result<usize, GraphError> {
        let g = self.nodes.get(node).ok_or(GraphError::NoNode(node))?;
        g.ports().params.iter().position(|n| *n == name).ok_or_else(|| GraphError::NoPort { node, port: name.into(), input: true })
    }

    pub fn set(&mut self, node: usize, param: usize, value: f32) {
        if let Some(g) = self.nodes.get_mut(node) {
            g.set(param, value);
        }
    }

    /// what `node` emitted on `port` in the last run (a sink reads its consumer's view here)
    pub fn outputs(&self, node: usize, port: &str) -> Result<&[Event], GraphError> {
        let p = self.port(node, port, false)?;
        Ok(self.outboxes[node].port(p))
    }

    pub fn take_stats(&mut self) -> Stats {
        std::mem::take(&mut self.stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator::Ports;
    use crate::names::{Names, Sym};
    use deck_core::tempo::TempoMap;

    /// passes its input on, `copies` times each – a doubling loop's worst case
    struct Echo {
        copies: usize,
    }
    impl Generator for Echo {
        fn ports(&self) -> Ports {
            Ports { ins: &["in"], outs: &["out"], params: &[] }
        }
        fn query(&mut self, _: &Span, ins: &Inbox, out: &mut Outbox) {
            for e in ins.port(0) {
                for _ in 0..self.copies {
                    out.push(0, e.clone());
                }
            }
        }
    }

    /// emits one trigger per window
    struct Tick(Sym);
    impl Generator for Tick {
        fn ports(&self) -> Ports {
            Ports { ins: &[], outs: &["out"], params: &[] }
        }
        fn query(&mut self, _: &Span, _: &Inbox, out: &mut Outbox) {
            out.push(0, Event::now(self.0));
        }
    }

    fn tempo() -> TempoMap {
        TempoMap::new(120.0, 4, 48_000.0)
    }

    #[test]
    fn the_live_hop_cap_is_the_shared_backstop() {
        assert_eq!(MAX_HOPS as u32, event_rules::MAX_HOPS);
    }

    #[test]
    fn a_loop_without_a_delay_is_refused() {
        let mut g = EventGraph::new();
        let (a, b) = (g.add(Echo { copies: 1 }), g.add(Echo { copies: 1 }));
        g.connect((a, "out"), (b, "in"), false).unwrap();
        g.connect((b, "out"), (a, "in"), false).unwrap();
        assert_eq!(g.build(), Err(GraphError::Cycle(vec![a, b])));
        assert!(matches!(g.connect((a, "nope"), (b, "in"), false), Err(GraphError::NoPort { .. })));
    }

    #[test]
    fn a_delayed_loop_runs_once_a_window_and_its_growth_is_capped() {
        let mut names = Names::new();
        let ping = names.event("test.ping").unwrap();
        let mut g = EventGraph::new();
        let (a, b) = (g.add(Echo { copies: 2 }), g.add(Echo { copies: 1 }));
        g.connect((a, "out"), (b, "in"), false).unwrap();
        g.connect((b, "out"), (a, "in"), true).unwrap();
        g.inject(a, "in", Event::now(ping)).unwrap();
        let t = tempo();
        let mut sizes = Vec::new();
        for w in 0..12 {
            g.run(&Span::frames(&t, w as f64 * 256.0, (w + 1) as f64 * 256.0)).unwrap();
            sizes.push(g.outputs(b, "out").unwrap().len());
        }
        // doubling each window: 2, 4, 8 … until the cap holds it
        assert_eq!(&sizes[..4], &[2, 4, 8, 16]);
        assert!(sizes.iter().all(|&n| n <= EDGE_CAP), "{sizes:?}");
        let s = g.take_stats();
        assert!(s.capped > 0 || s.hops > 0, "the runaway is counted: {s:?}");
    }

    #[test]
    fn hops_end_a_loop_that_keeps_one_event_alive() {
        let mut names = Names::new();
        let ping = names.event("test.ping").unwrap();
        let mut g = EventGraph::new();
        let (a, b) = (g.add(Echo { copies: 1 }), g.add(Echo { copies: 1 }));
        g.connect((a, "out"), (b, "in"), false).unwrap();
        g.connect((b, "out"), (a, "in"), true).unwrap();
        g.inject(a, "in", Event::now(ping)).unwrap();
        let t = tempo();
        let mut alive = 0;
        for w in 0..40 {
            g.run(&Span::frames(&t, w as f64 * 256.0, (w + 1) as f64 * 256.0)).unwrap();
            alive += g.outputs(b, "out").unwrap().len();
        }
        assert_eq!(alive, MAX_HOPS as usize / 2, "two hops a round trip, dropped at MAX_HOPS");
        assert_eq!(g.take_stats().hops, 1);
    }

    #[test]
    fn events_flow_in_order_through_a_chain() {
        let mut names = Names::new();
        let tick = names.event("test.tick").unwrap();
        let mut g = EventGraph::new();
        // added consumer first: the order comes from the edges, not from the adding
        let echo = g.add(Echo { copies: 1 });
        let src = g.add(Tick(tick));
        g.connect((src, "out"), (echo, "in"), false).unwrap();
        let t = tempo();
        g.run(&Span::frames(&t, 0.0, 256.0)).unwrap();
        let out = g.outputs(echo, "out").unwrap();
        assert_eq!(out.len(), 1, "the source ran first, in the same window");
        assert_eq!((out[0].name, out[0].hops), (tick, 1));
    }
}
