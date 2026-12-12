//! The Cathedral of decks over the relay (#188 phase 4, LIVE.md B.6): the deck's side of deck-space's relay client
//! (relay.rs, #366 – it decides the join, the keyframe, the pushes and answers, the pings and the status) on the
//! socket thread (live/socket.rs). What is the deck's alone: the frame's outbox in, the session's events, the sync and
//! the show clock out.
//!
//! - **A deck** joins as `musician` of the group `decks` with its being (`deck.graph`) and its values (`deck.values`,
//!   stream.rs – ≤ 30 / s); the conductor's push goes to its sync (`Syncs`, sync.rs), whose answers go back.
//! - **The conductor's deck** joins as `conductor` (a session token; a dev relay takes any) and hands the frame thread
//!   the decks' beings (`In`); its push (`Wire::push`) goes out once joined and again when the relay forgot it.
//! - **The show clock:** pongs, `tempo` anchors and the welcome go to the clock (`ShowLink`, stamped when read); its pings
//!   and a leading deck's anchor go out on the client's clock. A link for the clock alone sends no graph.
//! - **Far events (#442):** the engine's far side (`Wire::far`) goes to deck-space's `far::Side`, which asks, serves and moves them.
use crate::live::socket::{self, Side};
use crate::tempo::relay::ShowLink;
use deck_engine::sensors::Sensors;
use deck_space::far::{self, Chapter, FarTable};
use deck_space::relay::{Client, Options, Out, DECKS};
use protocol::{DeckGraph, DeckMidi, DeckQuality, DeckSynced, DeckValues, Pong, Role, SceneSync};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deck_space::space::wire::{In, Wire};
use deck_space::space::Join;

const POLL: Duration = Duration::from_millis(20);
/// the decks' group
pub const GROUP: &str = DECKS;

/// #195: a deck's sync as the link sees it (sync.rs's DeckSync): the conductor's push in, the answer out
pub trait Syncs: Send {
    fn push(&self, sync: SceneSync);
    /// the answer, if one newer than `seen` is there: its number and the answer
    fn synced(&self, seen: u64) -> Option<(u64, DeckSynced)>;
}

/// what the frame hands the link, in its order (MIDI only while joined: stale MIDI is dropped, not sent later)
enum Give {
    Values(DeckValues),
    Push(SceneSync),
    Quality(DeckQuality),
    Midi(DeckMidi),
    Far(FarTable),
    Chapter(Box<dyn Chapter>),
    Story(bool),
    Column(Option<String>),
}

/// the running client: its events, its outbox, its HUD line; stops when dropped
pub struct Link {
    pub rx: Receiver<In>,
    tx: Sender<Give>,
    pub status: Arc<Mutex<String>>,
    stop: Arc<AtomicBool>,
}

impl Drop for Link {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Link {
    /// Join `relay` (`ws://` or `wss://…/live/<code>`) as `join`; a deck announces `graph`, hands pushes to `sync`, plays beside `column`.
    #[allow(clippy::too_many_arguments)]
    pub fn start(relay: &str, join: Join, token: Option<String>, nick: Option<String>, graph: Option<DeckGraph>, sync: Option<Box<dyn Syncs>>, show: Option<Arc<ShowLink>>, column: Option<String>, sensors: Option<Arc<Sensors>>) -> Result<Link, String> {
        let conductor = join == Join::Conductor;
        let mut o = Options::new(relay, if conductor { Role::Conductor } else { Role::Musician }, Some(GROUP));
        o.nick = nick;
        o.filter_group = column;
        o.token = token.filter(|_| conductor);
        let mut client = Client::new(o)?;
        if let Some(g) = graph {
            client.set_graph(g);
        }
        let (events, rx) = mpsc::channel();
        let (tx, outbox) = mpsc::channel();
        let status = Arc::new(Mutex::new(client.line()));
        let stop = Arc::new(AtomicBool::new(false));
        let mut side = Deck { outbox, events, status: status.clone(), sync, seen: 0, show, far: far::Side::default(), chapter: None, sensors };
        let halt = stop.clone();
        std::thread::Builder::new().name("cathedral".into()).spawn(move || socket::run(client, &mut side, &halt, None, POLL)).map_err(|e| e.to_string())?;
        Ok(Link { rx, tx, status, stop })
    }
}

impl Link {
    /// #1194 unit 3: this deck hosts `chapter` (deck-spores `story::far::Host`): the link asks the relay for what it listens
    /// to, sends the canvas events its edits publish to whoever asked, and plays the far events that arrive on it
    pub fn chapter(&self, chapter: Box<dyn Chapter>) {
        let _ = self.tx.send(Give::Chapter(chapter));
    }
}

impl Wire for Link {
    // what the frame hands the link, in its order
    fn send(&self, values: DeckValues) { let _ = self.tx.send(Give::Values(values)); }
    fn push(&self, sync: SceneSync) { let _ = self.tx.send(Give::Push(sync)); }
    fn quality(&self, quality: DeckQuality) { let _ = self.tx.send(Give::Quality(quality)); }
    fn midi(&self, midi: DeckMidi) { let _ = self.tx.send(Give::Midi(midi)); }
    fn far(&self, table: FarTable) { let _ = self.tx.send(Give::Far(table)); }
    fn story(&self, on: bool) { let _ = self.tx.send(Give::Story(on)); }
    fn column(&self, column: Option<String>) { let _ = self.tx.send(Give::Column(column)); }

    fn recv(&self) -> Option<In> { self.rx.try_recv().ok() }
    fn status(&self) -> String { self.status.lock().map(|s| s.clone()).unwrap_or_default() }
}

/// the deck's side of the client
struct Deck {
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
