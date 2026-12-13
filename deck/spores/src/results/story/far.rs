//! Canvas events between decks (#1194, unit 2): the owner's default, every canvas event is exposed. A canvas use's event
//! leaves as `deck:<deck>/story:<chapter>/<scene>/<rep>#<event>` (`address`), the one grammar of `listen_address` under
//! the deck's name; a listener of another deck stores that address like any addressed event. The rule lives here, the
//! core decides: what the editor and a deck's link do is pass bytes (`linked` collects what left, `hear` takes what came).
//!
//! The chain's trail crosses as opaque ids (`event_rules::opaque`): no canvas, scene or spore name leaves a deck. The
//! deck that fired an end can tell its own id when the chain comes back, so a loop through several decks stops where it
//! closes, and says it went "a loop through <the far address>". The relay checks toon grants before it shares the hosted
//! canvas list.
use super::{addressed, advance_loops, authored, canvas, deliver, fire_targets, listener_on, loops_due, slots, StoryTrail, LOOP_TURN_INTERVAL};
use protocol::{DeckDraft, DeckDraftCanvas, DeckEvent};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[derive(Default)]
struct Link {
    /// this deck's name while a `linked` run is open
    deck: Option<String>,
    /// what left during the run
    out: Vec<DeckEvent>,
    /// the host says the relay is up: a far listener can be told something
    up: bool,
}

thread_local! {
    static LINK: RefCell<Link> = RefCell::new(Link::default());
}

/// The host's word on the far transport (the relay is joined): a far listener on a `deck:` address is reachable then
/// and its card stops saying "source unreachable" (`menu::UNREACHABLE`). Default and after a drop: not reachable.
pub fn set_relay(up: bool) {
    LINK.with(|link| link.borrow_mut().up = up);
}

/// What the host last said about the relay (`set_relay`): the cards drawn from it are drawn again when it changes.
pub fn relay_up() -> bool {
    LINK.with(|link| link.borrow().up)
}

/// Whether a listener of `address` can hear anything: a far address of a deck, the relay up.
pub(super) fn reachable(address: &str) -> bool {
    address.starts_with("deck:") && relay_up()
}

/// The far address of a canvas use's event, as `deck` exposes it: every event of every use, no setting.
pub fn address(deck: &str, chapter: &str, scene: &str, representation: &str, event: &str) -> String {
    format!("deck:{deck}/{}", super::listen_address(chapter, scene, representation, event))
}

/// The deck a far address names (`deck:<name>/…`).
pub fn deck_of(address: &str) -> Option<&str> {
    address.strip_prefix("deck:")?.split_once('/').map(|(deck, _)| deck)
}

/// Run `f`, the host's edit of the chapter on `deck` (a play, a hear, a save of a run's end), and give back every
/// canvas event it published, as the relay's `deck.events` carry them. A deck that is not linked never calls this and
/// loses nothing: the events still deliver on the chapter.
pub fn linked<R>(deck: &str, f: impl FnOnce() -> R) -> (R, Vec<DeckEvent>) {
    let before = LINK.with(|link| {
        let mut link = link.borrow_mut();
        (link.deck.replace(deck.to_string()), std::mem::take(&mut link.out))
    });
    let result = f();
    let out = LINK.with(|link| {
        let mut link = link.borrow_mut();
        link.deck = before.0;
        std::mem::replace(&mut link.out, before.1)
    });
    (result, out)
}

/// One event the chapter published, as it leaves while a run is `linked`.
pub(super) fn left(by: &super::Slot, name: &str, trail: &StoryTrail) {
    LINK.with(|link| {
        let mut link = link.borrow_mut();
        let Some(deck) = link.deck.clone() else { return };
        let (ids, rounds) = trail.leaving(&deck);
        link.out.push(DeckEvent {
            address: address(&deck, &by.chapter, &by.scene, &by.representation, name),
            name: name.to_string(),
            props: HashMap::new(),
            dur_s: None,
            origin: Some(deck),
            trail: Some(ids),
            rounds: Some(rounds.into_iter().map(|(id, count)| (id, u64::from(count))).collect()),
        });
    });
}

/// A far canvas event arrived on `deck` (#1194): every enabled `event:address` listener of the chapter storing its
/// address fires its wires, the chain's trail the ids that came with it, and what those firings publish is delivered on
/// and, as it leaves, returned for the link to send. `true` = a listener fired and the document changed: a save follows.
/// An event of this deck's own name, one without a deck address and one nobody listens to do nothing.
pub fn hear(doc: &mut Value, chapter: &str, deck: &str, event: &DeckEvent) -> Result<(bool, Vec<DeckEvent>), String> {
    let Some(from) = deck_of(&event.address) else { return Ok((false, Vec::new())) };
    if from == deck {
        return Ok((false, Vec::new()));
    }
    let rounds = event.rounds.iter().flatten().map(|(id, count)| (id.clone(), u32::try_from(*count).unwrap_or(u32::MAX))).collect();
    let trail = StoryTrail::arrived(deck, &event.address, event.trail.clone().unwrap_or_default(), rounds);
    let targets = addressed(doc, chapter, &event.address, None, false)?;
    if targets.is_empty() {
        return Ok((false, Vec::new()));
    }
    let (done, out) = linked(deck, || -> Result<(), String> {
        let produced = fire_targets(doc, targets, &trail)?;
        deliver(doc, produced)
    });
    done.map(|()| (true, out))
}

/// The far addresses the chapter listens to (an enabled `event:address` spore on a `deck:` address, on any canvas use),
/// each once: what the link asks the relay for (`deck.listen`). Nothing is asked for a listener switched off.
pub fn listens(doc: &Value, chapter: &str) -> Result<Vec<String>, String> {
    let mut found: Vec<String> = Vec::new();
    for (scene, representation) in slots(doc) {
        let Some(canvas) = canvas(doc, &scene, &representation).map(str::to_string) else { continue };
        let weave = authored(doc, chapter, &scene, &representation, &canvas, &representation)?;
        for spore in weave.spores.iter().filter(|spore| spore.kind == "event:address" && spore.address.starts_with("deck:")) {
            if listener_on(doc, chapter, &scene, &representation, spore)? && !found.contains(&spore.address) {
                found.push(spore.address.clone());
            }
        }
    }
    Ok(found)
}

type Edit = Box<dyn FnOnce(&mut Value) + Send>;

/// What a deck's code keeps of its hosted chapter (#1194 unit 3): the document to read and the edits to queue. The link
/// thread runs the edits (`Host::edits`), so every run of the chapter happens where the relay's events arrive.
#[derive(Clone)]
pub struct Hosted {
    doc: Arc<Mutex<Value>>,
    queue: Arc<Mutex<Vec<Edit>>>,
}

impl Hosted {
    /// queue an edit of the chapter document (a run, a switch) for the link thread: what it publishes is sent to whoever asked
    pub fn edit(&self, f: impl FnOnce(&mut Value) + Send + 'static) {
        self.queue.lock().unwrap_or_else(|e| e.into_inner()).push(Box::new(f));
    }

    /// the chapter document as it is now
    pub fn doc(&self) -> Value {
        self.doc.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// A deck that owns a chapter and a relay link as a deck (#1194 unit 3): the link thread (deck-space `far::Side::host`)
/// asks it what it listens to, runs the queued edits and the arrived far events on it, all wrapped in `linked`, and sends
/// what they published. The rules are this file's; the host passes bytes.
pub struct Host {
    deck: String,
    chapter: String,
    shared: Hosted,
    draft: DeckDraft,
    /// `listens` of the document as the last edit or arrival left it (read on every link step, so not recomputed each time)
    asked: Vec<String>,
    next_loop_turn: Instant,
}

impl Host {
    /// `doc` is the chapter `chapter` (its address in the document) of the deck named `deck`
    pub fn new(deck: &str, chapter: &str, doc: Value) -> (Host, Hosted) {
        let asked = listens(&doc, chapter).unwrap_or_default();
        let draft = DeckDraft { deck: deck.into(), chapter: chapter.into(), canvases: draft_canvases(&doc) };
        let shared = Hosted { doc: Arc::new(Mutex::new(doc)), queue: Arc::new(Mutex::new(Vec::new())) };
        (Host { deck: deck.to_string(), chapter: chapter.to_string(), shared: shared.clone(), draft, asked, next_loop_turn: Instant::now() }, shared)
    }
}

fn draft_canvases(doc: &Value) -> Vec<DeckDraftCanvas> {
    slots(doc).into_iter().map(|(scene, representation)| DeckDraftCanvas { scene, representation }).collect()
}

impl deck_space::far::Chapter for Host {
    fn deck(&self) -> String {
        self.deck.clone()
    }

    fn draft(&self) -> &DeckDraft {
        &self.draft
    }

    fn listens(&self) -> Vec<String> {
        self.asked.clone()
    }

    fn relay(&mut self, up: bool) {
        set_relay(up);
    }

    fn edits(&mut self) -> Vec<DeckEvent> {
        let queued = std::mem::take(&mut *self.shared.queue.lock().unwrap_or_else(|e| e.into_inner()));
        let mut out = Vec::new();
        for edit in queued {
            let mut doc = self.shared.doc.lock().unwrap_or_else(|e| e.into_inner());
            out.extend(linked(&self.deck, || edit(&mut doc)).1);
            self.asked = listens(&doc, &self.chapter).unwrap_or_default();
            self.draft.canvases = draft_canvases(&doc);
        }
        let now = Instant::now();
        if now >= self.next_loop_turn {
            self.next_loop_turn = now + LOOP_TURN_INTERVAL;
            let mut doc = self.shared.doc.lock().unwrap_or_else(|e| e.into_inner());
            if loops_due(&doc) {
                let mut next = doc.clone();
                let (advanced, published) = linked(&self.deck, || advance_loops(&mut next, &self.chapter));
                if advanced == Ok(true) {
                    *doc = next;
                    out.extend(published);
                    self.asked = listens(&doc, &self.chapter).unwrap_or_default();
                }
            }
        }
        out
    }

    fn hear(&mut self, events: Vec<DeckEvent>) -> Vec<DeckEvent> {
        let mut doc = self.shared.doc.lock().unwrap_or_else(|e| e.into_inner());
        let out = events.iter().filter_map(|event| hear(&mut doc, &self.chapter, &self.deck, event).ok()).flat_map(|(_, out)| out).collect();
        self.asked = listens(&doc, &self.chapter).unwrap_or_default();
        out
    }
}
