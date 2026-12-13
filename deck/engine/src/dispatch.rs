//! The events side of an engine's build (#236, research/EVENTS.md §16 "events first, playback second"): the name
//! dictionary every host interned into, the hosts' `listen` inputs (routes + one SPSC ring each) and – in thread mode –
//! the sequencer holding the generators. The routing itself (the dispatcher's queue and thread) is the platform's
//! scheduling (deck/native's audio/dispatch.rs): it takes `Routing` out of `Events::take_routing`.
//!
//! The drop counters (`Counters`: capped, past the hop limit, refused – compound events, send a reference –, late)
//! are shared atomics; the HUD shows them next to the glitch counter.
mod canvas;
use canvas::{CanvasInlet, CanvasSignals};
use super::sequencer::Sequencer;
use super::Sequencing;
use deck_core::tempo::BeatReader;
use deck_core::tempo::TempoMap;
use deck_events::{Event, Names, Route, Stats, Table};
use deck_space::scene_targets::{TargetEvent, TargetListener};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// What happened to events on their way (since the start), for the HUD.
#[derive(Debug, Default)]
pub struct Counters {
    /// copies delivered to a receiver
    pub routed: AtomicU64,
    /// over a queue's, a ring's or an edge's cap
    pub capped: AtomicU64,
    /// past the hop limit (deck-events MAX_HOPS)
    pub hops: AtomicU64,
    /// refused: compound events / payloads (send a reference)
    pub refused: AtomicU64,
    /// a window the render had already passed (sequencer.rs), or an event its block took late
    pub late: AtomicU64,
}

impl Counters {
    pub fn add(&self, s: Stats) {
        for (c, n) in [(&self.capped, s.capped), (&self.hops, s.hops), (&self.refused, s.refused)] {
            if n > 0 {
                c.fetch_add(n, Ordering::Relaxed);
            }
        }
    }

    /// every event lost on the way: capped + hops + refused + late
    pub fn dropped(&self) -> u64 {
        [&self.capped, &self.hops, &self.refused, &self.late].iter().map(|c| c.load(Ordering::Relaxed)).sum()
    }
}

/// The events side of an engine's build (`Handles::events`): the name dictionary every host interned into, where the
/// hosts' generators run, their `listen` inputs (routes + rings) and – on the thread – the sequencer holding them.
pub struct Events {
    canvas: std::collections::HashMap<String, Arc<CanvasSignals>>,
    local_cards: std::collections::HashMap<String, String>,
    pub names: Names,
    pub(super) mode: Sequencing,
    pub(super) routes: Vec<Route>,
    pub(super) outlets: Vec<rtrb::Producer<Event>>,
    /// the module event outputs' deck-events events (#342, evhost.rs) for the platform to route
    pub(super) outbox: Vec<rtrb::Consumer<Event>>,
    /// the slot of each outbox ring, `<node>.<port>` (#442: what another deck may ask for)
    pub(super) outbox_slots: Vec<String>,
    /// #442: the far world nodes' cables (evhost.rs): (the address, its `listen`, the ring into the cabled input) –
    /// the platform's link fills them with the events another deck sends
    pub(super) far: Vec<(String, Vec<String>, rtrb::Producer<Event>)>,
    /// #1159: the far world nodes' `value` outlets (lib.rs): (the address, the ring into the control half's slot) –
    /// the platform's link fills them with the values another deck sends
    pub(super) far_values: Vec<(String, rtrb::Producer<f32>)>,
    /// #1213: the DMX world nodes' `value` outlets: (the suggested universe, channel, ring into the control half)
    pub(super) dmx_values: Vec<(Option<u16>, u16, rtrb::Producer<f32>)>,
    /// (world node, its cables) of the `generator` world nodes (#430): taken by the node's block
    #[cfg(feature = "modules")]
    pub(super) generators: Vec<(usize, Vec<super::evhost::Link>)>,
    // Source slot -> its own GUI button rings. Never included in take_far or the dispatcher.
    buttons: Vec<(String, Event, rtrb::Producer<Event>)>,
    targets: Vec<(TargetListener, Event, rtrb::Producer<Event>)>,
    pub(super) patch_starts: std::collections::HashMap<String, Vec<PatchStart>>,
    sequencer: Option<Sequencer>,
    pub counters: Arc<Counters>,
}

struct MidiStart {
    filter: deck_space::world::Filter,
    port: deck_events::Sym,
    channel: deck_events::Sym,
    note: deck_events::Sym,
}

struct DmxStart {
    filter: deck_space::world::Filter,
    universe: deck_events::Sym,
    channel: deck_events::Sym,
    threshold: deck_events::Sym,
    /// the trigger as a patch start plays it: the same default note a hand or canvas start sends
    start: Event,
}

pub(super) struct PatchStart {
    ring: rtrb::Consumer<Event>,
    midi: Option<MidiStart>,
    dmx: Option<DmxStart>,
    /// a motion shake or a camera blink plays the same default start note a hand or DMX trigger plays (#1215 U12)
    trigger: Option<Event>,
    canvas: Option<CanvasInlet>,
    publisher: Option<Arc<CanvasSignals>>,
}

impl PatchStart {
    pub fn take(&mut self) -> Option<Event> {
        while let Ok(mut event) = self.ring.pop() {
            if let Some(midi) = &self.midi {
                if !midi.filter.passes(event.props.get(midi.port), event.props.get(midi.channel)) { continue; }
                event.name = midi.note;
            }
            if let Some(dmx) = &self.dmx {
                if !dmx.filter.passes_dmx(event.props.get(dmx.universe), event.props.get(dmx.channel), event.props.get(dmx.threshold)) { continue; }
                return Some(dmx.start.clone());
            }
            if let Some(start) = &self.trigger {
                return Some(start.clone());
            }
            return Some(event);
        }
        let canvas = self.canvas.as_ref()?;
        canvas.take()
    }

    pub fn report(&self, started: usize, refused: usize, counters: &Counters) {
        if let Some(publisher) = &self.publisher {
            publisher.emit(deck_space::world::canvas_events::STARTED, started, counters);
            publisher.emit(deck_space::world::canvas_events::REFUSED, refused, counters);
        }
    }
}

impl Events {
    pub(super) fn new(mode: Sequencing) -> Events {
        Events {
            names: Names::new(),
            mode,
            routes: Vec::new(),
            outlets: Vec::new(),
            outbox: Vec::new(),
            outbox_slots: Vec::new(),
            far: Vec::new(),
            far_values: Vec::new(),
            dmx_values: Vec::new(),
            buttons: Vec::new(),
            targets: Vec::new(),
            canvas: Default::default(),
            local_cards: Default::default(),
            patch_starts: Default::default(),
            #[cfg(feature = "modules")]
            generators: Vec::new(),
            sequencer: None,
            counters: Arc::new(Counters::default()),
        }
    }

    fn button_event(&mut self, name: &str) -> anyhow::Result<Event> {
        let mut event = Event::now(self.names.event(name).map_err(anyhow::Error::msg)?);
        if deck_space::world::is_note(name) {
            event = event.with(self.names.key("pitch").map_err(anyhow::Error::msg)?, 440.0)
                .lasting(deck_events::Time::Seconds(0.25));
        }
        Ok(event)
    }

    pub(super) fn button_ring(&mut self, slot: String, name: &str) -> anyhow::Result<rtrb::Consumer<Event>> {
        let event = self.button_event(name)?;
        let (send, receive) = rtrb::RingBuffer::new(deck_events::graph::INJECT_CAP);
        self.buttons.push((slot, event, send));
        Ok(receive)
    }

    pub(super) fn target_ring(&mut self, listener: TargetListener, name: &str) -> anyhow::Result<rtrb::Consumer<Event>> {
        let event = self.button_event(name)?;
        let (send, receive) = rtrb::RingBuffer::new(deck_events::graph::INJECT_CAP);
        self.targets.push((listener, event, send));
        Ok(receive)
    }

    pub(super) fn wire_patch_starts(&mut self, graph: &deck_space::graph::Graph) -> anyhow::Result<()> {
        use deck_space::graph::{Kind, PortType};
        use deck_space::world::CANVAS_TRACK;
        let mut listeners = self.canvas_listeners(graph)?;
        for (index, link) in graph.links.iter().enumerate() {
            let target = &graph.nodes[link.to.0];
            if link.ty != PortType::Event || target.kind != Kind::Events { continue; }
            let source = &graph.nodes[link.from.0];
            let slot = format!("{}.{}", source.id, source.kind.outputs()[link.from.1].name);
            let ring = self.button_ring(slot, deck_space::world::HAND_START)?;
            let world = deck_space::world::World::of(source)?;
            let publisher = target.str(CANVAS_TRACK).and_then(|track| self.canvas.get(track)).cloned();
            let mut inlets = vec![PatchStart { ring, midi: None, dmx: None, trigger: None, canvas: listeners.remove(&index), publisher: publisher.clone() }];
            if world.source == deck_space::world::Source::Midi {
                // Only the local MIDI dispatcher writes this ring. FarTable has separate producers.
                let on = self.names.event("midi.note").map_err(anyhow::Error::msg)?;
                let note = self.names.event(deck_space::world::HAND_START).map_err(anyhow::Error::msg)?;
                let port = self.names.key("port").map_err(anyhow::Error::msg)?;
                let channel = self.names.key("ch").map_err(anyhow::Error::msg)?;
                let (send, ring) = rtrb::RingBuffer::new(deck_events::graph::INJECT_CAP);
                self.routes.push(Route { on: deck_events::Match::Name(on), to: self.outlets.len() });
                self.outlets.push(send);
                inlets.push(PatchStart { ring, canvas: None, publisher: publisher.clone(), dmx: None, trigger: None, midi: Some(MidiStart { filter: world.filter, port, channel, note }) });
            }
            if matches!(&world.source, deck_space::world::Source::Dmx { .. }) && world.listen.iter().any(|name| name == deck_events::adapters::dmx::CROSS) {
                // Only the device input path writes this ring; far events keep their own producers.
                let on = self.names.event(deck_events::adapters::dmx::CROSS).map_err(anyhow::Error::msg)?;
                let universe = self.names.key("universe").map_err(anyhow::Error::msg)?;
                let channel = self.names.key("ch").map_err(anyhow::Error::msg)?;
                let threshold = self.names.key("threshold").map_err(anyhow::Error::msg)?;
                let (send, ring) = rtrb::RingBuffer::new(deck_events::graph::INJECT_CAP);
                self.routes.push(Route { on: deck_events::Match::Name(on), to: self.outlets.len() });
                self.outlets.push(send);
                let start = self.button_event(deck_space::world::HAND_START)?;
                inlets.push(PatchStart { ring, canvas: None, publisher: publisher.clone(), midi: None, trigger: None, dmx: Some(DmxStart { filter: world.filter, universe, channel, threshold, start }) });
            }
            if world.source == deck_space::world::Source::Motion {
                // The motion device input path writes this ring; the shake itself is a trigger, so the patch start is
                // the same default note a hand or a DMX crossing plays.
                let on = self.names.event(deck_events::adapters::motion::SHAKE).map_err(anyhow::Error::msg)?;
                let (send, ring) = rtrb::RingBuffer::new(deck_events::graph::INJECT_CAP);
                self.routes.push(Route { on: deck_events::Match::Name(on), to: self.outlets.len() });
                self.outlets.push(send);
                let start = self.button_event(deck_space::world::HAND_START)?;
                inlets.push(PatchStart { ring, canvas: None, publisher: publisher.clone(), midi: None, dmx: None, trigger: Some(start) });
            }
            if world.source == deck_space::world::Source::Camera {
                // #1215 U12: the camera device input path writes this ring (U7's blink); like a shake it is a trigger,
                // so the patch start plays the same default note a hand or a DMX crossing plays. Without this branch a
                // blink could only reach a module's event input (U7's engine test), not a slot's spore.
                let on = self.names.event(deck_events::adapters::camera::BLINK).map_err(anyhow::Error::msg)?;
                let (send, ring) = rtrb::RingBuffer::new(deck_events::graph::INJECT_CAP);
                self.routes.push(Route { on: deck_events::Match::Name(on), to: self.outlets.len() });
                self.outlets.push(send);
                let start = self.button_event(deck_space::world::HAND_START)?;
                inlets.push(PatchStart { ring, canvas: None, publisher: publisher.clone(), midi: None, dmx: None, trigger: Some(start) });
            }
            if let deck_space::world::Source::Target(listener) = world.source {
                // A target transition starts the patch with the same note as a local press.
                let ring = self.target_ring(listener, deck_space::world::HAND_START)?;
                inlets.push(PatchStart { ring, canvas: None, publisher, midi: None, dmx: None, trigger: None });
            }
            self.patch_starts.entry(target.id.clone()).or_default().extend(inlets);
        }
        Ok(())
    }

    /// Press one local event control. Reserve room on every cable before sending any copy.
    pub fn fire_spore(&mut self, slot: &str) -> Result<usize, &'static str> {
        let refuse = |why| {
            if let Some(signals) = self.local_cards.get(slot).and_then(|track| self.canvas.get(track)) {
                signals.emit(deck_space::world::canvas_events::REFUSED, 1, &self.counters);
            }
            Err(why)
        };
        let mut count = 0;
        for (_, _, tx) in self.buttons.iter().filter(|(source, ..)| source == slot) {
            if tx.is_full() { return refuse("The event inlet is full."); }
            count += 1;
        }
        if count == 0 { return refuse("No playable event inlet is wired to this spore."); }
        for (_, event, tx) in self.buttons.iter_mut().filter(|(source, ..)| source == slot) {
            // Single producer. Between the check and this push the consumer can only free space.
            tx.push(event.clone()).map_err(|_| "The event inlet is full.")?;
        }
        Ok(count)
    }

    /// Deliver only to wired listeners that match the deck scene, target and transition.
    pub fn target_input(&mut self, event: &TargetEvent) -> usize {
        let mut delivered = 0;
        let mut capped = 0;
        for (_, message, tx) in self.targets.iter_mut().filter(|(listener, _, _)| listener.hears(event)) {
            if tx.push(message.clone()).is_ok() {
                delivered += 1;
            } else {
                capped += 1;
            }
        }
        if delivered > 0 {
            self.counters.routed.fetch_add(delivered as u64, Ordering::Relaxed);
        }
        if capped > 0 {
            self.counters.capped.fetch_add(capped, Ordering::Relaxed);
        }
        delivered
    }

    pub fn mode(&self) -> Sequencing {
        self.mode
    }

    /// the sequencer the thread-mode hosts join (made with the first)
    pub(super) fn sequencer(&mut self, beats: &BeatReader, own: TempoMap) -> &mut Sequencer {
        let counters = &self.counters;
        self.sequencer.get_or_insert_with(|| {
            let beats = BeatReader { shared: beats.shared.clone(), frames: beats.frames.clone() };
            Sequencer::new(beats, own, counters.clone())
        })
    }

    /// the hosts' sequencer (thread mode, a scene with a host) – to `spawn`, or to `fill` by hand (tests)
    pub fn take_sequencer(&mut self) -> Option<Sequencer> {
        self.sequencer.take()
    }

    /// whether any host listens to events (a dispatcher is needed)
    pub fn has_routes(&self) -> bool {
        !self.routes.is_empty()
    }

    /// What the modules' event outputs emit (#342): one ring per output port, deck-events events with their true time
    /// (a note with its `dur`) – the platform drains them into its dispatcher. Taken once.
    pub fn take_outbox(&mut self) -> Vec<rtrb::Consumer<Event>> {
        self.outbox_slots.clear();
        std::mem::take(&mut self.outbox)
    }

    /// `take_outbox` with each ring's slot, `<node>.<port>` (#442: the link offers them to other decks). Taken once.
    pub fn take_outbox_slots(&mut self) -> Vec<(String, rtrb::Consumer<Event>)> {
        let slots = std::mem::take(&mut self.outbox_slots);
        slots.into_iter().zip(std::mem::take(&mut self.outbox)).collect()
    }

    /// #442: the far world nodes' cables – (the address, its `listen`, the ring into the cabled input), one per cable;
    /// the platform's link pushes what the named deck sends. Taken once.
    pub fn take_far(&mut self) -> Vec<(String, Vec<String>, rtrb::Producer<Event>)> {
        std::mem::take(&mut self.far)
    }

    /// #1159: the far world nodes' `value` outlets' rings – (the address, the ring into the control half), one per
    /// cabled `value` output; the platform's link pushes the values another deck sends. Taken once.
    pub fn take_far_values(&mut self) -> Vec<(String, rtrb::Producer<f32>)> {
        std::mem::take(&mut self.far_values)
    }

    /// #1213: the DMX world nodes' `value` outlet rings – (suggested universe, channel 1…512, ring into the control
    /// half), one per cabled output; the device input path pushes normalized values (0…1). Taken once.
    pub fn take_dmx_values(&mut self) -> Vec<(Option<u16>, u16, rtrb::Producer<f32>)> {
        std::mem::take(&mut self.dmx_values)
    }

    /// the cables of the generator world node `node` (#430), taken once
    #[cfg(feature = "modules")]
    pub(super) fn take_generator(&mut self, node: usize) -> Vec<super::evhost::Link> {
        let at = self.generators.iter().position(|(n, _)| *n == node);
        at.map(|i| self.generators.swap_remove(i).1).unwrap_or_default()
    }

    /// the routing for a dispatcher: the table over every name interned so far, the hosts' input rings (taken)
    pub fn take_routing(&mut self) -> Routing {
        let outlets = std::mem::take(&mut self.outlets);
        Routing { table: Arc::new(Table::new(&self.names, &self.routes, outlets.len())), outlets }
    }
}

/// a routing table and the receivers' rings it names (outlet i = `outlets[i]`)
pub struct Routing {
    pub table: Arc<Table>,
    pub outlets: Vec<rtrb::Producer<Event>>,
}
