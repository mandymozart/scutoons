use super::{Counters, Events};
use deck_events::Event;
use std::collections::HashMap;
use std::sync::{Arc, atomic::{AtomicUsize, Ordering}};

/// One bounded counter per authored listener. These unit notifications carry no
/// payload, survive no scene swap, and cannot be filled by the relay dispatcher.
#[derive(Default)]
pub(super) struct CanvasSignals {
    started: Vec<Arc<AtomicUsize>>,
    refused: Vec<Arc<AtomicUsize>>,
}

impl CanvasSignals {
    pub(super) fn emit(&self, started: bool, count: usize, counters: &Counters) {
        if count == 0 { return; }
        for pending in if started { &self.started } else { &self.refused } {
            let cap = deck_events::graph::INJECT_CAP;
            // fetch_update is the stable spelling on the workspace MSRV.
            #[allow(deprecated)]
            let before = pending.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n|
                Some(n.saturating_add(count).min(cap))).expect("always supplies a new count");
            let lost = count.saturating_sub(cap - before);
            if lost > 0 { counters.capped.fetch_add(lost as u64, Ordering::Relaxed); }
        }
    }
}

pub(super) struct CanvasInlet {
    pending: Arc<AtomicUsize>,
    start: Event,
}

impl CanvasInlet {
    pub(super) fn take(&self) -> Option<Event> {
        #[allow(deprecated)] // workspace MSRV
        self.pending.fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| n.checked_sub(1)).ok()?;
        Some(self.start.clone())
    }
}

impl Events {
    pub(super) fn canvas_listeners(&mut self, graph: &deck_space::graph::Graph) -> anyhow::Result<HashMap<usize, CanvasInlet>> {
        use deck_space::world::{canvas_events, Source, World, CANVAS_TRACK};
        use deck_space::graph::{Kind, PortType};
        let mut signals = HashMap::<String, CanvasSignals>::new();
        let mut listeners = HashMap::new();
        for node in graph.nodes.iter().filter(|n| n.kind == Kind::World) {
            if let Some(track) = node.str(CANVAS_TRACK) {
                if matches!(node.str("source"), Some("hand" | "midi" | "canvas")) {
                    self.local_cards.insert(format!("{}.events", node.id), track.to_owned());
                }
            }
        }
        for (index, link) in graph.links.iter().enumerate().filter(|(_, l)| l.ty == PortType::Event) {
            let source = &graph.nodes[link.from.0];
            if source.str("source") != Some("canvas") || source.kind != Kind::World { continue; }
            let world = World::of(source)?;
            if let Source::Canvas(origin) = world.source {
                anyhow::ensure!(graph.nodes.iter().any(|n| n.str(CANVAS_TRACK) == Some(&origin)
                    && deck_space::world::sound_events(n.kind.name(), &n.params).contains(&world.listen[0].as_str())),
                    "No active {} publisher at track:{origin}.", world.listen[0]);
                let signal = signals.entry(origin).or_default();
                let pending = Arc::new(AtomicUsize::new(0));
                if world.listen[0] == canvas_events::STARTED { signal.started.push(pending.clone()); }
                else { signal.refused.push(pending.clone()); }
                let start = self.button_event(deck_space::world::HAND_START)?;
                listeners.insert(index, CanvasInlet { pending, start });
            }
        }
        self.canvas = signals.into_iter().map(|(track, signals)| (track, Arc::new(signals))).collect();
        Ok(listeners)
    }
}
