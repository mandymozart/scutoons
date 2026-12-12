//! The deck's side of deck-space's relay client (#188 phase 4, LIVE.md B.6), out of link.rs: the `Side` the socket thread
//! drives. The frame's outbox in, the session's events, the sync and the show clock out, the far events (#442) and the
//! deck's sensors (#1215 U12: a heard `hand.motion` through U9's one writer, A6). link.rs keeps the join, the frame's
//! `Wire` and the hold (`Link`); a child of the `space` module, feature `live`, like link.rs.
use crate::live::socket::{self, Side};
use crate::tempo::relay::ShowLink;
use deck_engine::sensors::Sensors;
use deck_space::far::{self, Chapter, FarTable};
use deck_space::relay::{Client, Out};
use protocol::{DeckMidi, DeckQuality, DeckValues, Pong, SceneSync};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex};

use deck_space::space::wire::In;

use super::link::Syncs;

/// what the frame hands the link, in its order (MIDI only while joined: stale MIDI is dropped, not sent later)
pub(super) enum Give {
    Values(DeckValues),
    Push(SceneSync),
    Quality(DeckQuality),
    Midi(DeckMidi),
    Far(FarTable),
    Chapter(Box<dyn Chapter>),
    Story(bool),
    Column(Option<String>),
}

/// the deck's side of the client
pub(super) struct Deck {
    outbox: Receiver<Give>,
    events: Sender<In>,
    status: Arc<Mutex<String>>,
    sync: Option<Box<dyn Syncs>>,
    /// the last sync answer handed to the client
    seen: u64,
    show: Option<Arc<ShowLink>>,
    far: far::Side,
    /// #1194 unit 3: the chapter this deck hosts, if one (`Link::chapter`): its canvas events go over the relay as `deck:<name>/…`
    chapter: Option<Box<dyn Chapter>>,
    /// #1215 U12: the deck's sensor readings – a heard `hand.motion` lands here through U9's one writer (A6), on this
    /// thread, because the engine's sensors never wait (a seqlock) and its modules read the newest sample before a call
    sensors: Option<Arc<Sensors>>,
}

impl Deck {
    /// The client's side of a link: the frame's outbox and the session's events, the HUD line's `status`, the sync and the
    /// show clock, and the deck's sensor readings (None = no engine).
    pub(super) fn new(outbox: Receiver<Give>, events: Sender<In>, status: Arc<Mutex<String>>, sync: Option<Box<dyn Syncs>>, show: Option<Arc<ShowLink>>, sensors: Option<Arc<Sensors>>) -> Deck {
        Deck { outbox, events, status, sync, seen: 0, show, far: far::Side::default(), chapter: None, sensors }
    }
}

impl Side for Deck {
    fn feed(&mut self, c: &mut Client, now: f64) {
        while let Ok(g) = self.outbox.try_recv() {
            match g {
                Give::Values(v) => c.values(v),
                Give::Push(s) => c.push(s),
                Give::Quality(q) => c.quality(q),
                Give::Midi(m) => c.midi(m),
                Give::Far(t) => self.far.attach(t, c, now),
                Give::Chapter(chapter) => self.chapter = Some(chapter),
                Give::Story(on) => c.set_story(now, on),
                Give::Column(column) => c.set_column(column),
            }
        }
        if let Some(chapter) = self.chapter.as_mut() {
            self.far.host(chapter.as_mut(), c, now);
        }
        self.far.poll(c, now);
        if let Some((n, r)) = self.sync.as_ref().and_then(|y| y.synced(self.seen)) {
            self.seen = n;
            c.synced(now, r);
        }
        if let Some(s) = &self.show {
            // #321: the pings the clock asks for; a leader's anchor once joined
            if s.take_ping().is_some() {
                c.ping(now);
            }
            if c.joined() {
                if let Some(t) = s.take_tempo() {
                    c.tempo(t);
                }
            }
        }
    }

    fn hear(&mut self, out: Out, c: &Client) {
        match out {
            Out::Status(_) => {
                if let Ok(mut s) = self.status.lock() {
                    *s = c.line();
                }
            }
            Out::Joined { client, .. } => {
                tracing::info!("cathedral: {client} (session {})", c.code());
                let _ = self.events.send(In::Me(client));
                if let Some(s) = &self.show {
                    s.joined();
                }
            }
            Out::Pong { t0, t1, .. } => {
                if let Some(s) = &self.show {
                    s.pong(&Pong { t0, t1 });
                }
            }
            Out::Tempo { tempo, .. } => {
                if let Some(s) = &self.show {
                    s.tempo(&tempo);
                }
            }
            Out::Sync(s) => {
                if let Some(y) = &self.sync {
                    y.push(s);
                }
            }
            Out::Deck(i) => {
                let _ = self.events.send(i);
            }
            // #1215 U12: a deck hears a phone's motion (#1214) – the one writer for every sensor family (A6) takes it,
            // where the module nodes that declare `motion` will read it before their next call
            Out::HandMotion { motion, .. } => {
                if let Some(sensors) = &self.sensors {
                    crate::sensors::adopt_motion(sensors, &mut (), &motion);
                }
            }
            other => { self.far.hear(&other, socket::now_ms()); }
        }
    }
}
