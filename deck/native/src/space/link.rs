//! The Cathedral of decks over the relay (#188 phase 4, LIVE.md B.6): the deck's side of deck-space's relay client
//! (relay.rs, #366 – it decides the join, the keyframe, the pushes and answers, the pings and the status) on the
//! socket thread (live/socket.rs). What is the deck's alone: the frame's outbox in, the session's events, the sync and
//! the show clock out. The client's `Side` is deck.rs's (beside it, a child of this module's parent): its outbox, its
//! events, its sensors.
//!
//! - **A deck** joins as `musician` of the group `decks` with its being (`deck.graph`) and its values (`deck.values`,
//!   stream.rs – ≤ 30 / s); the conductor's push goes to its sync (`Syncs`, sync.rs), whose answers go back.
//! - **The conductor's deck** joins as `conductor` (a session token; a dev relay takes any) and hands the frame thread
//!   the decks' beings (`In`); its push (`Wire::push`) goes out once joined and again when the relay forgot it.
//! - **The show clock:** pongs, `tempo` anchors and the welcome go to the clock (`ShowLink`, stamped when read); its pings
//!   and a leading deck's anchor go out on the client's clock. A link for the clock alone sends no graph.
//! - **Far events (#442):** the engine's far side (`Wire::far`) goes to deck-space's `far::Side`, which asks, serves and moves them.
use crate::live::socket;
use crate::tempo::relay::ShowLink;
use deck_engine::sensors::Sensors;
use deck_space::far::{Chapter, FarTable};
use deck_space::relay::{Client, Options, DECKS};
use protocol::{DeckGraph, DeckMidi, DeckQuality, DeckSynced, DeckValues, Role, SceneSync};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use deck_space::space::wire::{In, Wire};
use deck_space::space::Join;

use super::deck::{Deck, Give};

const POLL: Duration = Duration::from_millis(20);
/// the decks' group
pub const GROUP: &str = DECKS;

/// #195: a deck's sync as the link sees it (sync.rs's DeckSync): the conductor's push in, the answer out
pub trait Syncs: Send {
    fn push(&self, sync: SceneSync);
    /// the answer, if one newer than `seen` is there: its number and the answer
    fn synced(&self, seen: u64) -> Option<(u64, DeckSynced)>;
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
        let mut side = Deck::new(outbox, events, status.clone(), sync, show, sensors);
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

    /// `chapter` for another thread: the hosted chapter goes to the link once its draft is loaded (story.rs, off the frame)
    pub fn chapter_later(&self) -> impl FnOnce(Box<dyn Chapter>) + Send + 'static {
        let tx = self.tx.clone();
        move |chapter| {
            let _ = tx.send(Give::Chapter(chapter));
        }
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
