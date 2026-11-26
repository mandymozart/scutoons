//! The dispatcher (#236, research/EVENTS.md §16 "events first, playback second"): adapters (MIDI, the network, the
//! story …) push events into one bounded MPSC queue (`Inlet::send` never blocks – full = dropped and counted); a
//! high-priority thread (not the audio thread) owns the routing table (deck-events route.rs) and fans each event out
//! to the receivers that listen to its name or domain – today the hosts' `listen` inputs, one SPSC ring (rtrb) each,
//! drained by the sequencer (or by the block, in the in-block fallback) before its next window. Routing never waits
//! for a receiver: a full ring drops that copy and counts it.
//!
//! The table is immutable; a patch change builds a new one (with the new hosts' rings) and swaps it whole
//! (`Inlet::swap`): the swap travels through the same queue, so every event before it goes by the old table and every
//! one after it by the new – no lock anywhere on the hot path, no table mutated while in use. Names are interned at
//! load (the engine's `Names`); a name interned later has no receivers.
//!
//! The tables, the rings and the counters are deck-engine's (dispatch.rs there); this file is the queue and the thread.
//! A scene whose routes take `midi.note` (a MIDI `world` node) also gets the live MIDI in (midi_in.rs) feeding the queue.
use super::glitch::Glitches;
use deck_engine::dispatch::{Counters, Events, Routing};
use deck_events::{Event, Stats};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender, TrySendError};
use std::sync::Arc;
use std::time::Duration;

/// events waiting for the dispatcher at most (more are dropped and counted)
pub const QUEUE: usize = 1024;

/// Start the threads a scene with hosts needs: the sequencer (thread mode), the dispatcher and – when a route takes
/// `midi.note` – the live MIDI in. None without hosts.
pub fn start(events: &mut Events, glitches: Arc<Glitches>) -> std::io::Result<Option<Running>> {
    let seq = events.take_sequencer();
    #[cfg(feature = "midi")]
    let venue_midi = {
        use crate::stage_environment::StageEnvironment;
        StageEnvironment::read(&StageEnvironment::path()).ok().is_some_and(|environment| {
            environment.venue().is_some_and(|venue| !venue.midi.is_empty())
        })
    };
    #[cfg(not(feature = "midi"))]
    let venue_midi = false;
    if seq.is_none() && !events.has_routes() && !venue_midi {
        return Ok(None);
    }
    let seq = seq.map(|s| super::sequencer::spawn(s, glitches)).transpose()?;
    let routing = events.take_routing();
    let hears_midi = events.names.get("midi.note").is_some_and(|n| !routing.table.targets(n).is_empty());
    let (d, inlet) = Dispatcher::new(routing, events.counters.clone());
    let dispatch = d.spawn()?;
    #[cfg(feature = "midi")]
    let (hardware_tx, hardware_midi) = sync_channel(128);
    #[cfg(feature = "midi")]
    let midi = match hears_midi || venue_midi {
        true => Some(super::midi_in::spawn(super::midi_in::System, events.names.clone(), inlet.clone(), hardware_tx)?),
        false => None,
    };
    #[cfg(not(feature = "midi"))]
    if hears_midi {
        tracing::warn!("MIDI in: this build has no `midi` feature – the MIDI world nodes hear nothing");
    }
    Ok(Some(Running {
        inlet,
        counters: events.counters.clone(),
        #[cfg(feature = "midi")]
        _midi: midi,
        #[cfg(feature = "midi")]
        hardware_midi,
        _dispatch: dispatch,
        _seq: seq,
    }))
}

enum Msg {
    Event(Event),
    Swap(Routing),
}

/// An adapter's handle on the dispatcher (clone one per adapter).
#[derive(Clone)]
pub struct Inlet {
    tx: SyncSender<Msg>,
    counters: Arc<Counters>,
}

impl Inlet {
    /// queue `e` for routing; false = the queue is full (counted) or the dispatcher is gone. Never blocks.
    pub fn send(&self, e: Event) -> bool {
        match self.tx.try_send(Msg::Event(e)) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.counters.capped.fetch_add(1, Ordering::Relaxed);
                false
            }
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// a patch change: the new table replaces the old one after the events queued before it (waits for room – a
    /// patch change is no adapter's hot path)
    pub fn swap(&self, r: Routing) -> bool {
        self.tx.send(Msg::Swap(r)).is_ok()
    }
}

pub struct Dispatcher {
    rx: Receiver<Msg>,
    routing: Routing,
    counters: Arc<Counters>,
    stats: Stats,
}

impl Dispatcher {
    pub fn new(routing: Routing, counters: Arc<Counters>) -> (Dispatcher, Inlet) {
        let (tx, rx) = sync_channel(QUEUE);
        (Dispatcher { rx, routing, counters: counters.clone(), stats: Stats::default() }, Inlet { tx, counters })
    }

    fn handle(&mut self, m: Msg) {
        match m {
            Msg::Swap(r) => self.routing = r,
            Msg::Event(e) => {
                let outlets = &mut self.routing.outlets;
                let n = self.routing.table.route(e, &mut self.stats, |o, e| outlets.get_mut(o).is_some_and(|r| r.push(e).is_ok()));
                if n > 0 {
                    self.counters.routed.fetch_add(n as u64, Ordering::Relaxed);
                }
                if self.stats != Stats::default() {
                    self.counters.add(std::mem::take(&mut self.stats));
                }
            }
        }
    }

    /// route everything queued now; returns how many messages (the thread's loop, and the tests')
    pub fn drain(&mut self) -> usize {
        let mut n = 0;
        while let Ok(m) = self.rx.try_recv() {
            self.handle(m);
            n += 1;
        }
        n
    }

    /// The dispatcher on a thread of its own ("events-dispatch", high priority, not the audio thread's): it wakes on
    /// each event. Dropping the handle stops it.
    pub fn spawn(mut self) -> std::io::Result<Thread> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let handle = std::thread::Builder::new().name("events-dispatch".into()).spawn(move || {
            if let Err(e) = super::priority::raise_high() {
                tracing::warn!("events: the dispatcher at normal priority ({e})");
            }
            while !flag.load(Ordering::Relaxed) {
                match self.rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(m) => self.handle(m),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            }
        })?;
        Ok(Thread { stop, handle: Some(handle) })
    }
}

/// the running dispatcher: dropping it stops the thread
pub struct Thread {
    stop: Arc<AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Thread {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

/// a scene's event threads; dropping it stops them
pub struct Running {
    pub inlet: Inlet,
    pub counters: Arc<Counters>,
    #[cfg(feature = "midi")]
    _midi: Option<super::midi_in::Thread>,
    #[cfg(feature = "midi")]
    hardware_midi: Receiver<[u8; 3]>,
    _dispatch: Thread,
    _seq: Option<super::sequencer::Thread>,
}

impl Running {
    #[cfg(feature = "midi")]
    pub fn hardware_midi(&self) -> impl Iterator<Item = [u8; 3]> + '_ {
        self.hardware_midi.try_iter()
    }

    #[cfg(feature = "midi")]
    pub fn enable_hardware_midi(&mut self, names: deck_events::Names) -> std::io::Result<()> {
        if self._midi.is_none() {
            let (tx, rx) = sync_channel(128);
            self._midi = Some(super::midi_in::spawn(super::midi_in::System, names, self.inlet.clone(), tx)?);
            self.hardware_midi = rx;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use deck_events::{Match, Names, Route, Table};

    /// a routing with `outlets` rings of 64 and their consumers
    fn routing(names: &Names, routes: &[Route], outlets: usize) -> (Routing, Vec<rtrb::Consumer<Event>>) {
        let (tx, rx): (Vec<_>, Vec<_>) = (0..outlets).map(|_| rtrb::RingBuffer::new(64)).unzip();
        (Routing { table: Arc::new(Table::new(names, routes, outlets)), outlets: tx }, rx)
    }

    #[test]
    fn a_swap_takes_effect_between_the_events_around_it() {
        let mut n = Names::new();
        let (note, pitch) = (n.event("music.note").unwrap(), n.key("pitch").unwrap());
        let (old, mut a) = routing(&n, &[Route { on: Match::Name(note), to: 0 }], 1);
        let (new, mut b) = routing(&n, &[Route { on: Match::Name(note), to: 0 }], 1);
        let (mut d, inlet) = Dispatcher::new(old, Arc::default());
        assert!(inlet.send(Event::now(note).with(pitch, 1.0)));
        assert!(inlet.swap(new));
        assert!(inlet.send(Event::now(note).with(pitch, 2.0)));
        assert_eq!(d.drain(), 3);
        assert_eq!(a[0].pop().unwrap().props.get(pitch), Some(1.0), "before the swap: the old table");
        assert!(a[0].pop().is_err());
        let e = b[0].pop().unwrap();
        assert_eq!((e.props.get(pitch), e.hops), (Some(2.0), 1), "after it: the new one; one hop");
        assert_eq!(d.counters.routed.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn full_queues_and_rings_drop_and_count() {
        let mut n = Names::new();
        let note = n.event("music.note").unwrap();
        let (r, _rx) = routing(&n, &[Route { on: Match::Name(note), to: 0 }], 1);
        let (mut d, inlet) = Dispatcher::new(r, Arc::default());
        let sent = (0..QUEUE + 5).filter(|_| inlet.send(Event::now(note))).count();
        assert_eq!(sent, QUEUE, "the queue holds QUEUE, the rest is refused at once");
        d.drain();
        let c = d.counters.clone();
        // 5 over the queue, then 64 fit the ring and the rest of QUEUE is over its cap
        assert_eq!(c.routed.load(Ordering::Relaxed), 64);
        assert_eq!(c.capped.load(Ordering::Relaxed), 5 + QUEUE as u64 - 64);
        inlet.send(Event::now(note).containing(vec![Event::now(note)]));
        d.drain();
        assert_eq!(c.refused.load(Ordering::Relaxed), 1, "a compound event: send a reference");
    }

    /// the dispatcher thread wakes on each event: the time from `send` until the event is in its receiver's ring
    #[test]
    fn the_dispatcher_thread_routes_within_a_fraction_of_a_block() {
        let mut n = Names::new();
        let note = n.event("music.note").unwrap();
        let (r, mut rx) = routing(&n, &[Route { on: Match::Name(note), to: 0 }], 1);
        let (d, inlet) = Dispatcher::new(r, Arc::default());
        let _thread = d.spawn().unwrap();
        let mut us: Vec<f64> = (0..500)
            .map(|_| {
                let t0 = std::time::Instant::now();
                inlet.send(Event::now(note));
                while rx[0].pop().is_err() {
                    assert!(t0.elapsed().as_secs() < 2, "routed");
                    std::hint::spin_loop();
                }
                t0.elapsed().as_secs_f64() * 1e6
            })
            .collect();
        us.sort_by(f64::total_cmp);
        let (median, p99) = (us[us.len() / 2], us[us.len() * 99 / 100]);
        println!("dispatcher: send → receiver's ring median {median:.1} µs, p99 {p99:.1} µs");
        // a block is 5333 µs at 48 kHz; a loaded CI machine may be slow, but not a block slow at the median
        assert!(median < 2_000.0, "median {median} µs");
    }
}
