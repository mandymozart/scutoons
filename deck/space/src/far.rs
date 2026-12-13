//! Events between linked decks (#442, research/MODULE-WIRING.md §3, EVENTS-VS-PARAMS.md §5 "another deck is a world
//! node with a stated way of arriving"): the rules of both sides, platform-free – the link thread of a deck drives them.
//!
//! - **Asking.** A deck whose rig has far world nodes (world.rs `Source::Far`) sends their absolute addresses as
//!   `deck.listen` to the group `decks`, on each welcome and every `LISTEN_MS` (relay.rs `Client::set_listen`). A
//!   subscription not refreshed for `LAPSE_MS` lapses (`Subscriptions`), so a deck that left stops being served.
//! - **Offering.** The deck an address names answers: its `deck:` place is this deck's name (deck.toml `name`), its holder
//!   place (`character:` / `item:`) is the rig it plays, the leaf names one of its event outputs (`offers`). The scene
//!   place is not checked until scenes hold rigs. What else an address names gets no answer, so the asking node stays
//!   silent (wiring.rs lists every far node as playing only while the deck it names is in the session).
//! - **Sending.** Every event output of the engine writes deck-events events into its outbox ring (deck-engine evhost
//!   "out to the world"); the link drains them (`FarTable::drain`) and sends what a subscriber asked for as `deck.events`
//!   to that client alone: the name, the props by key, a note's length in seconds (`leaving`).
//! - **Arriving.** `deck.events` from any deck: each event goes into the ring of every far world node cabled under that
//!   address whose `listen` takes the name (`arrived`, `FarTable::take`), as a deck-events event with this engine's
//!   names, at `Time::Now` – it plays at frame 0 of the next block (one late is counted, deck-engine evhost). Lining
//!   far events up on relay time is a later slice.
//!
//! The rings are the engine's (rtrb); here they are closures, so this crate names no ring type.
use crate::relay::{Client, Out};
use crate::rig::address::{Address, Place};
use deck_events::{Event, Names, Time};
use protocol::DeckEvent;
use std::collections::HashMap;

/// a deck with far world nodes asks again every `LISTEN_MS`; a subscription not asked for again within `LAPSE_MS` lapses
/// (the protocol's one pair, #517: the relay's story asks lapse alike)
pub use protocol::{LAPSE_MS, LISTEN_MS};

/// one far world node's cable: where its events go in
pub struct FarInlet {
    /// the absolute address the node names (as written)
    pub address: String,
    /// the names the node lets through (world.rs `listen`)
    pub listen: Vec<String>,
    /// into the engine's ring (false: full – the event is dropped)
    pub push: Box<dyn FnMut(Event) -> bool + Send>,
}

/// one event output of this deck's engine: where its events come out
pub struct FarOutlet {
    /// the compiled slot `<node>.<port>` (a flattened rig's `<track>_<node>.<port>`)
    pub slot: String,
    /// the engine's ring, drained
    pub pop: Box<dyn FnMut() -> Option<Event> + Send>,
}

/// the wire name a continuous value rides on (#1159): one `deck.events` event per sample, `props["value"]` the float.
/// Never an engine's event name – `take` intercepts it before the inlets' `listen` filters run.
pub const VALUE_EVENT: &str = "control.value";
/// the prop carrying a `control.value` event's float
pub const VALUE_PROP: &str = "value";
/// how far a control value must move before the next `control.value` goes out (latest wins, never a backlog)
pub const VALUE_EPS: f32 = 0.0005;

/// one far world node's `value` output cabled in the rig (#1159): where the addressed control's values go in
pub struct FarValueInlet {
    /// the absolute address the node names (as written)
    pub address: String,
    /// into the engine's control ring (false: full – the value is dropped)
    pub push: Box<dyn FnMut(f32) -> bool + Send>,
}

/// one control output of this deck's scene another deck may ask for (#1159): where its newest value is read
pub struct FarValueOutlet {
    /// the compiled slot `<node>.<port>` (a flattened rig's `<track>_<node>.<port>`)
    pub slot: String,
    /// the output's newest value; None = read failed
    pub next: Box<dyn FnMut() -> Option<f32> + Send>,
    /// what last went out (None = nothing sent yet – a new subscriber gets the current value)
    sent: Option<f32>,
}

impl FarValueOutlet {
    /// a control output another deck may ask for: `slot` its compiled `<node>.<port>`, `next` reads its newest value
    pub fn new(slot: String, next: Box<dyn FnMut() -> Option<f32> + Send>) -> FarValueOutlet {
        FarValueOutlet { slot, next, sent: None }
    }
}

/// What a deck's link holds for far events: who this deck is, its engine's names, where far events go in and where its own
/// come out.
pub struct FarTable {
    /// this deck's name (deck.toml `name`): the place `deck:<name>`; none = it answers no listen
    pub name: Option<String>,
    /// the rig it plays (the played scene's name: `character.catpope`)
    pub subject: String,
    pub names: Names,
    pub inlets: Vec<FarInlet>,
    pub outlets: Vec<FarOutlet>,
    /// #1159: the far world nodes' `value` outputs (continuous inlets) and this scene's offerable control outputs
    pub value_inlets: Vec<FarValueInlet>,
    pub value_outlets: Vec<FarValueOutlet>,
    /// the engine's tempo (a length in beats becomes seconds on it; none = 120 bpm)
    pub tempo: Option<std::sync::Arc<deck_core::tempo::Shared>>,
}

impl FarTable {
    /// the addresses this deck asks for, each once, in order
    pub fn addresses(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for i in self.inlets.iter().map(|i| &i.address).chain(self.value_inlets.iter().map(|i| &i.address)) {
            if !out.contains(i) {
                out.push(i.clone());
            }
        }
        out
    }

    /// the slots this deck can offer
    pub fn slots(&self) -> Vec<String> {
        self.outlets.iter().map(|o| o.slot.clone()).collect()
    }

    /// #1159: the control slots this deck can offer
    pub fn value_slots(&self) -> Vec<String> {
        self.value_outlets.iter().map(|o| o.slot.clone()).collect()
    }

    /// the (address, slot) pairs of `addresses` this deck answers (`offers`) – event outputs and control outputs alike
    pub fn offers(&self, addresses: &[String]) -> Vec<(String, String)> {
        let slots: Vec<String> = self.slots().into_iter().chain(self.value_slots()).collect();
        offers(self.name.as_deref(), &self.subject, &slots, addresses)
    }

    /// Events that arrived for this deck: a `control.value` into every value inlet of its address, each other event
    /// into every inlet of its address whose filter takes the name; the number pushed.
    pub fn take(&mut self, events: &[DeckEvent]) -> usize {
        let mut n = 0;
        for e in events {
            if e.name == VALUE_EVENT {
                let Some(&v) = e.props.get(VALUE_PROP) else { continue };
                for inlet in self.value_inlets.iter_mut().filter(|i| i.address == e.address) {
                    if (inlet.push)(v as f32) {
                        n += 1;
                    }
                }
                continue;
            }
            let Some(ev) = arrived(e, &self.names) else { continue };
            for inlet in self.inlets.iter_mut().filter(|i| i.address == e.address && crate::world::shares_a_name(std::slice::from_ref(&e.name), &i.listen)) {
                if (inlet.push)(ev.clone()) {
                    n += 1;
                }
            }
        }
        n
    }

    /// Drain every outlet: what a subscriber asked for goes to `out` as (client, event); the rest is dropped. A length
    /// in beats becomes seconds on the engine's tempo. A control output is read only while somebody wants it and goes
    /// out as `control.value` events when it moved `VALUE_EPS`.
    pub fn drain(&mut self, subs: &Subscriptions, out: &mut Vec<(String, DeckEvent)>) {
        let bpm = self.tempo.as_ref().and_then(|t| t.map()).map_or(120.0, |(m, _)| m.bpm);
        for o in &mut self.outlets {
            while let Some(e) = (o.pop)() {
                for (client, address) in subs.wanting(&o.slot) {
                    out.push((client.to_string(), leaving(&e, &self.names, address, bpm)));
                }
            }
        }
        for o in &mut self.value_outlets {
            let wants: Vec<(String, String)> = subs.wanting(&o.slot).map(|(c, a)| (c.to_string(), a.to_string())).collect();
            if wants.is_empty() {
                continue;
            }
            let Some(v) = (o.next)() else { continue };
            if o.sent.is_some_and(|s| (v - s).abs() <= VALUE_EPS) {
                continue;
            }
            o.sent = Some(v);
            for (client, address) in wants {
                out.push((client, DeckEvent { address, name: VALUE_EVENT.to_string(), props: HashMap::from([(VALUE_PROP.to_string(), f64::from(v))]), dur_s: None, origin: None, trail: None, rounds: None }));
            }
        }
    }
}

/// Which of `addresses` a deck named `name`, playing `subject`, with the event output `slots`, answers: (address, slot).
pub fn offers(name: Option<&str>, subject: &str, slots: &[String], addresses: &[String]) -> Vec<(String, String)> {
    let Some(name) = name else { return Vec::new() };
    let own = Place::of_subject(subject);
    addresses
        .iter()
        .filter_map(|text| {
            let a = Address::parse(text).ok()?;
            let deck = a.places.iter().find(|p| p.kind == "deck")?;
            if deck.id != name {
                return None;
            }
            let holder = a.places.iter().find(|p| p.kind == "character" || p.kind == "item")?;
            if Some(holder) != own.as_ref() {
                return None;
            }
            let slot = a.leaf.slot()?;
            slots.contains(&slot).then(|| (text.clone(), slot))
        })
        .collect()
}

/// a deck-events event as the wire carries it: its name and props by key, a length in seconds (beats on `bpm`)
pub fn leaving(e: &Event, names: &Names, address: &str, bpm: f64) -> DeckEvent {
    let dur_s = match e.dur {
        Some(Time::Seconds(s)) => Some(s),
        Some(Time::Beats(b)) if bpm > 0.0 => Some(b * 60.0 / bpm),
        _ => None,
    };
    DeckEvent {
        address: address.to_string(),
        name: names.name(e.name).to_string(),
        props: e.props.iter().map(|(k, v)| (names.name(k).to_string(), f64::from(v))).collect(),
        dur_s,
        origin: None,
        trail: None,
        rounds: None,
    }
}

/// a wire event as this engine's deck-events event, at `Time::Now`; none when the engine never interned the name
pub fn arrived(e: &DeckEvent, names: &Names) -> Option<Event> {
    let name = names.get(&e.name)?;
    let mut ev = Event::new(name, Time::Now);
    for (k, v) in &e.props {
        if let Some(key) = names.get(k) {
            ev.props.set(key, *v as f32);
        }
    }
    if let Some(d) = e.dur_s {
        ev.dur = Some(Time::Seconds(d));
    }
    ev.source = Some(format!("far:{}", e.address));
    Some(ev)
}

/// A deck's side of far events on its link thread, platform-free: the table once the frame handed it over, who asked
/// this deck for what, the per-poll drain. deck-native's link.rs only calls `attach`, `poll` and `hear`.
#[derive(Default)]
pub struct Side {
    table: Option<FarTable>,
    subs: Subscriptions,
    /// scratch: (client, event) per poll
    sending: Vec<(String, DeckEvent)>,
    /// canvas events of the open chapter (#1194)
    story: Story,
    /// #1242: targets on other decks, asked for and answered (far_poses.rs)
    poses: crate::far_poses::Poses,
}

/// A deck's canvas events (#1194): they come from and go to the chapter the host holds (deck-spores `story::far`), not
/// from the engine's rings, so the host hands them over and takes what arrived; the rules of asking and serving are the
/// rig events' – the same `deck.listen` and `deck.events`, a lapse alike. This crate holds no story logic.
#[derive(Default)]
struct Story {
    /// this deck's name: the place `deck:<name>` a canvas event's address starts with
    name: Option<String>,
    /// the far addresses the chapter listens to
    listens: Vec<String>,
    /// who asked for which of this deck's canvas events: client -> (addresses, when it last asked)
    subs: HashMap<String, (Vec<String>, f64)>,
    /// what the chapter published, to send at the next poll
    out: Vec<DeckEvent>,
    /// what arrived for the chapter, for the host to take
    inbox: Vec<DeckEvent>,
}

/// whether `address` names a canvas event (`deck:<deck>/story:…`), not a rig port (`/deck:<deck>/scene:…`)
pub fn is_story(address: &str) -> bool {
    address.starts_with("deck:")
}

/// The chapter a deck hosts (#1194 unit 3), as the link thread sees it: the document stays the host's (deck-spores'
/// `story::far::Host` holds it and the rules), this crate only asks it, in the order the link needs. Everything runs on
/// the link thread, so a host may keep thread-local state there.
pub trait Chapter: Send {
    /// this deck's name for its canvas events (deck.toml `name`)
    fn deck(&self) -> String;
    /// The chapter's canvas addresses for the relay's private discovery list.
    fn draft(&self) -> &protocol::DeckDraft;
    /// the far addresses the chapter listens to now
    fn listens(&self) -> Vec<String>;
    /// the relay is joined (or not): what the chapter's cards say about reachability
    fn relay(&mut self, up: bool);
    /// the edits the deck queued since the last step, run on the chapter; the canvas events they published
    fn edits(&mut self) -> Vec<DeckEvent>;
    /// far events that arrived, played on the chapter; the canvas events those runs published
    fn hear(&mut self, events: Vec<DeckEvent>) -> Vec<DeckEvent>;
}

impl Side {
    /// #1242: a side whose targets meet the frame on `poses`' board (a test's own; `default` takes the process's one)
    pub fn with_poses(poses: crate::far_poses::Poses) -> Side {
        Side { poses, ..Side::default() }
    }

    /// this deck's name for what other decks ask of it: its rig table's, else its chapter's (deck.toml `name`)
    fn name(&self) -> Option<&str> {
        self.table.as_ref().and_then(|t| t.name.as_deref()).or(self.story.name.as_deref())
    }

    /// the engine's side arrived from the frame: ask for its far addresses, forget who asked the old engine
    pub fn attach(&mut self, table: FarTable, c: &mut Client, now: f64) {
        self.table = Some(table);
        c.set_listen(now, self.asking());
        self.subs = Subscriptions::default();
    }

    /// everything this deck asks the relay for: its rig's far addresses and the canvas events its chapter listens to
    fn asking(&self) -> Vec<String> {
        let mut all = self.table.as_ref().map(FarTable::addresses).unwrap_or_default();
        for address in self.story.listens.iter().cloned().chain(self.poses.addresses()) {
            if !all.contains(&address) {
                all.push(address);
            }
        }
        all
    }

    /// #1194: this deck's name for the canvas events it exposes (`deck.toml` `name`) and the far addresses its chapter
    /// listens to (deck-spores `story::far::listens`); asked of the relay now and every `LISTEN_MS`
    pub fn story_home(&mut self, name: Option<String>, listens: Vec<String>, c: &mut Client, now: f64) {
        let changed = self.story.listens != listens;
        self.story.name = name;
        self.story.listens = listens;
        if changed {
            c.set_listen(now, self.asking());
        }
    }

    /// #1194 unit 3: one step of a deck hosting a chapter, before `poll`: the relay state to its cards, its name and what
    /// it listens to to the relay, its queued edits' events and the answers to what arrived out to whoever asked
    pub fn host(&mut self, chapter: &mut dyn Chapter, c: &mut Client, now: f64) {
        chapter.relay(c.joined());
        self.story_home(Some(chapter.deck()), chapter.listens(), c, now);
        self.story_send(chapter.edits());
        let heard = self.story_take();
        if !heard.is_empty() {
            let out = chapter.hear(heard);
            self.story_send(out);
            // what the arrival switched on (a listener that was off) is asked for at once
            self.story_home(Some(chapter.deck()), chapter.listens(), c, now);
        }
        c.set_draft(chapter.draft());
    }

    /// #1194: the canvas events the chapter published (deck-spores `story::far::linked`), sent at the next poll to whoever
    /// asked for their address – every canvas event is exposed, an event nobody asked for goes nowhere
    pub fn story_send(&mut self, events: Vec<DeckEvent>) {
        if self.story.name.is_some() {
            self.story.out.extend(events);
        }
    }

    /// #1194: the canvas events that arrived for the chapter, oldest first (deck-spores `story::far::hear`)
    pub fn story_take(&mut self) -> Vec<DeckEvent> {
        std::mem::take(&mut self.story.inbox)
    }

    /// #1194: some other deck asks this deck's canvas events: the addresses of its listen that name this deck's name
    fn story_asked(&mut self, client: &str, addresses: &[String], now: f64) {
        let Some(name) = self.story.name.as_deref() else { return };
        let prefix = format!("deck:{name}/");
        let mine: Vec<String> = addresses.iter().filter(|a| a.starts_with(&prefix)).cloned().collect();
        if mine.is_empty() {
            self.story.subs.remove(client);
        } else {
            self.story.subs.insert(client.to_string(), (mine, now));
        }
    }

    /// each poll: this deck's event outputs to their subscribers (one message per client, in arrival order), lapsed
    /// subscriptions dropped
    pub fn poll(&mut self, c: &mut Client, now: f64) {
        // #1242: the targets' positions out, the relay's state to the frame; what the camera points at now is asked for
        if self.poses.poll(c, now) {
            c.set_listen(now, self.asking());
        }
        self.story.subs.retain(|_, (_, at)| now - *at < LAPSE_MS);
        for event in std::mem::take(&mut self.story.out) {
            let clients: Vec<String> = self.story.subs.iter().filter(|(_, (addresses, _))| addresses.contains(&event.address)).map(|(client, _)| client.clone()).collect();
            for client in clients {
                c.events(&client, vec![event.clone()]);
            }
        }
        let Some(table) = self.table.as_mut() else { return };
        self.subs.expire(now);
        self.sending.clear();
        table.drain(&self.subs, &mut self.sending);
        while let Some((client, _)) = self.sending.first() {
            let client = client.clone();
            let events: Vec<DeckEvent> = self.sending.iter().filter(|(cl, _)| *cl == client).map(|(_, e)| e.clone()).collect();
            self.sending.retain(|(cl, _)| *cl != client);
            c.events(&client, events);
        }
    }

    /// what the client says: another deck's ask (what names this deck's outputs is served from now on) or events for
    /// this deck's far world nodes (into their rings). True when it was one of these.
    pub fn hear(&mut self, out: &Out, now: f64) -> bool {
        match out {
            Out::Listen { client, addresses } => {
                self.story_asked(client, addresses, now);
                let name = self.name().map(str::to_string);
                self.poses.listen(name.as_deref(), client, addresses, now);
                if let Some(t) = &self.table {
                    let offered = t.offers(addresses);
                    if !offered.is_empty() {
                        tracing::info!("far events: {client} asks for {}", offered.iter().map(|(a, _)| a.as_str()).collect::<Vec<_>>().join(", "));
                    }
                    self.subs.listen(client, offered, now);
                }
                true
            }
            Out::Events { events, .. } => {
                let events = self.poses.take(events.clone(), now);
                let (canvas, rig): (Vec<DeckEvent>, Vec<DeckEvent>) = events.into_iter().partition(|e| is_story(&e.address));
                self.story.inbox.extend(canvas);
                if let Some(t) = self.table.as_mut() {
                    t.take(&rig);
                }
                true
            }
            _ => false,
        }
    }

    /// who asks this deck now (the HUD, tests)
    pub fn asked_by(&self) -> usize {
        self.subs.by_client.len()
    }
}

/// Who asked this deck for which of its outputs: client → ((address, slot) pairs, when it last asked).
#[derive(Default)]
pub struct Subscriptions {
    by_client: HashMap<String, (Vec<(String, String)>, f64)>,
}

impl Subscriptions {
    /// `client` asked (again) for `offered` – what `offers` matched of its listen; nothing matched = it is gone
    pub fn listen(&mut self, client: &str, offered: Vec<(String, String)>, now: f64) {
        if offered.is_empty() {
            self.by_client.remove(client);
        } else {
            self.by_client.insert(client.to_string(), (offered, now));
        }
    }

    /// drop what was not asked for again within `LAPSE_MS`
    pub fn expire(&mut self, now: f64) {
        self.by_client.retain(|_, (_, at)| now - *at < LAPSE_MS);
    }

    pub fn is_empty(&self) -> bool {
        self.by_client.is_empty()
    }

    /// the (client, address) pairs that want `slot`
    pub fn wanting<'a>(&'a self, slot: &'a str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        self.by_client.iter().flat_map(move |(client, (pairs, _))| pairs.iter().filter(move |(_, s)| s == slot).map(move |(a, _)| (client.as_str(), a.as_str())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    const SEQ: &str = "/deck:left/scene:nave/character:catpope/analog:seq.notes";

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn a_deck_offers_what_names_it_its_rig_and_an_output_it_has() {
        let slots = s(&["analog_seq.notes", "voice_melody.cv"]);
        let asked = s(&[SEQ, "/deck:right/scene:nave/character:catpope/analog:seq.notes", "/deck:left/scene:nave/character:boy/analog:seq.notes", "/deck:left/scene:nave/character:catpope/analog:seq.nope", "/deck:left/scene:nave/character:catpope/voice:@gain", "character:catpope/analog:seq.notes", "nonsense//"]);
        assert_eq!(offers(Some("left"), "character.catpope", &slots, &asked), [(SEQ.to_string(), "analog_seq.notes".to_string())]);
        assert_eq!(offers(Some("left"), "character.catpope.pope", &slots, &asked).len(), 1, "a persona's rig is the character's place");
        assert!(offers(None, "character.catpope", &slots, &asked).is_empty(), "a deck without a name answers nobody");
        assert!(offers(Some("left"), "item.incense_burner", &slots, &asked).is_empty());
    }

    #[test]
    fn an_event_crosses_the_wire_and_comes_back_with_this_engines_names() {
        let mut names = Names::new();
        let (note, pitch, vel) = (names.event("music.note").unwrap(), names.key("pitch").unwrap(), names.key("vel").unwrap());
        let e = Event::beats(note, 3.0).lasting(Time::Beats(0.5)).with(pitch, 440.0).with(vel, 0.8);
        let w = leaving(&e, &names, SEQ, 120.0);
        assert_eq!((w.address.as_str(), w.name.as_str(), w.dur_s), (SEQ, "music.note", Some(0.25)));
        assert_eq!((w.props["pitch"], w.props["vel"] as f32), (440.0, 0.8f32), "props as the f32 they were");
        let back = arrived(&w, &names).unwrap();
        assert_eq!((back.name, back.start, back.dur), (note, Time::Now, Some(Time::Seconds(0.25))));
        assert_eq!((back.props.get(pitch), back.props.get(vel)), (Some(440.0), Some(0.8)));
        assert_eq!(back.source.as_deref(), Some(&format!("far:{SEQ}")[..]));
        let unknown = DeckEvent { address: SEQ.into(), name: "story.cue".into(), props: HashMap::new(), dur_s: None, origin: None, trail: None, rounds: None };
        assert!(arrived(&unknown, &names).is_none(), "a name this engine never interned reaches nobody");
    }

    #[test]
    fn subscriptions_lapse_and_a_table_routes_both_ways() {
        let mut subs = Subscriptions::default();
        subs.listen("c7", vec![(SEQ.to_string(), "analog_seq.notes".to_string())], 0.0);
        subs.listen("c8", vec![("x".to_string(), "voice_melody.cv".to_string())], 0.0);
        assert_eq!(subs.wanting("analog_seq.notes").collect::<Vec<_>>(), [("c7", SEQ)]);
        subs.expire(LAPSE_MS - 1.0);
        assert!(!subs.is_empty());
        subs.listen("c8", vec![("x".to_string(), "voice_melody.cv".to_string())], LAPSE_MS);
        subs.expire(LAPSE_MS + 1.0);
        assert!(subs.wanting("analog_seq.notes").next().is_none() && subs.wanting("voice_melody.cv").next().is_some(), "c7 lapsed, c8 asked again");
        subs.listen("c8", vec![], LAPSE_MS);
        assert!(subs.is_empty(), "a listen that matches nothing ends it");

        // a table: an outlet's note goes to the subscriber; an arriving event lands in the inlets of its address that take the name
        let mut names = Names::new();
        let note = names.event("music.note").unwrap();
        names.event("story.cue").unwrap();
        let queue = Arc::new(Mutex::new(vec![Event::now(note)]));
        let got = Arc::new(Mutex::new(Vec::<Event>::new()));
        let (q, g, g2) = (queue.clone(), got.clone(), got.clone());
        let mut table = FarTable {
            name: Some("left".into()),
            subject: "character.catpope".into(),
            names,
            inlets: vec![
                FarInlet { address: SEQ.into(), listen: s(&["music.note"]), push: Box::new(move |e| { g.lock().unwrap().push(e); true }) },
                FarInlet { address: SEQ.into(), listen: s(&["story.cue"]), push: Box::new(move |e| { g2.lock().unwrap().push(e); true }) },
            ],
            outlets: vec![FarOutlet { slot: "analog_seq.notes".into(), pop: Box::new(move || q.lock().unwrap().pop()) }],
            value_inlets: Vec::new(),
            value_outlets: Vec::new(),
            tempo: None,
        };
        assert_eq!(table.addresses(), [SEQ]);
        let mut subs = Subscriptions::default();
        subs.listen("c7", table.offers(&s(&[SEQ])), 0.0);
        let mut out = Vec::new();
        table.drain(&subs, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].0.as_str(), out[0].1.name.as_str()), ("c7", "music.note"));
        assert_eq!(table.take(&out.iter().map(|(_, e)| e.clone()).collect::<Vec<_>>()), 1, "the note inlet takes it, the cue inlet does not");
        assert_eq!(got.lock().unwrap().len(), 1);
    }

    /// the link's side: the table attached asks once joined, another deck's ask is served on the next poll, events for
    /// this deck land in their ring, anything else is not its business
    #[test]
    fn the_side_asks_serves_and_takes() {
        use crate::relay::{Options, DECKS};
        use protocol::Role;
        let mut names = Names::new();
        let note = names.event("music.note").unwrap();
        let queue = Arc::new(Mutex::new(Vec::<Event>::new()));
        let got = Arc::new(Mutex::new(Vec::<Event>::new()));
        let (q, g) = (queue.clone(), got.clone());
        let table = FarTable {
            name: Some("left".into()),
            subject: "character.catpope".into(),
            names,
            inlets: vec![FarInlet { address: "/deck:right/scene:x/character:boy/voice:seq.notes".into(), listen: s(&["music.note"]), push: Box::new(move |e| { g.lock().unwrap().push(e); true }) }],
            outlets: vec![FarOutlet { slot: "analog_seq.notes".into(), pop: Box::new(move || q.lock().unwrap().pop()) }],
            value_inlets: Vec::new(),
            value_outlets: Vec::new(),
            tempo: None,
        };
        let mut c = Client::new(Options::new("ws://h:7700/live/CATH", Role::Musician, Some(DECKS))).unwrap();
        c.start(0.0);
        c.opened(0.0);
        c.text(0.0, r#"{"v":1,"seq":1,"from":"relay","kind":"welcome","p":{"client":"c3","snapshot":{},"now":0}}"#);
        c.take();
        let mut side = Side::default();
        side.attach(table, &mut c, 0.0);
        let kinds = |outs: Vec<Out>| -> Vec<String> { outs.into_iter().filter_map(|o| if let Out::Send(t) = o { serde_json::from_str::<serde_json::Value>(&t).ok().map(|v| v["kind"].as_str().unwrap_or("").to_string()) } else { None }).collect() };
        assert_eq!(kinds(c.take()), ["deck.listen"]);
        assert!(side.hear(&Out::Listen { client: "c7".into(), addresses: s(&[SEQ]) }, 1.0));
        assert_eq!(side.asked_by(), 1);
        queue.lock().unwrap().push(Event::now(note));
        side.poll(&mut c, 2.0);
        assert_eq!(kinds(c.take()), ["deck.events"], "the subscriber gets the note");
        assert!(side.hear(&Out::Events { client: "c9".into(), events: vec![DeckEvent { address: "/deck:right/scene:x/character:boy/voice:seq.notes".into(), name: "music.note".into(), props: HashMap::new(), dur_s: None, origin: None, trail: None, rounds: None }] }, 3.0));
        assert_eq!(got.lock().unwrap().len(), 1);
        assert!(!side.hear(&Out::Close {}, 3.0));
        side.poll(&mut c, 3.0 + LAPSE_MS);
        assert_eq!(side.asked_by(), 0, "c7 never asked again");
    }

    /// #1194: a deck's canvas events go to whoever asked for their address, and what arrives for the chapter waits for the
    /// host; an ask for another deck's events and a rig event are not mixed up with them
    #[test]
    fn canvas_events_go_to_who_asked_and_arrive_in_the_hosts_inbox() {
        const MINE: &str = "deck:left/story:chapter:catpope:3/story-25/render#canvas.failed";
        const THEIRS: &str = "deck:right/story:chapter:catpope:3/story-26/render#canvas.failed";
        use crate::relay::{Options, DECKS};
        use protocol::Role;
        let mut c = Client::new(Options::new("ws://h:7700/live/CATH", Role::Musician, Some(DECKS))).unwrap();
        c.start(0.0);
        c.opened(0.0);
        c.text(0.0, r#"{"v":1,"seq":1,"from":"relay","kind":"welcome","p":{"client":"c3","snapshot":{},"now":0}}"#);
        c.take();
        let kinds = |outs: Vec<Out>| -> Vec<String> { outs.into_iter().filter_map(|o| if let Out::Send(t) = o { serde_json::from_str::<serde_json::Value>(&t).ok().map(|v| v["kind"].as_str().unwrap_or("").to_string()) } else { None }).collect() };
        let event = |address: &str| DeckEvent { address: address.into(), name: "canvas.failed".into(), props: HashMap::new(), dur_s: None, origin: Some("left".into()), trail: Some(vec!["00ff".into()]), rounds: None };
        let mut side = Side::default();
        // this deck is `left` and its chapter listens to `right`'s event: it asks for that, a deck without a rig table too
        side.story_home(Some("left".into()), s(&[THEIRS]), &mut c, 0.0);
        assert_eq!(kinds(c.take()), ["deck.listen"]);
        // nobody asked for MINE yet: it goes nowhere
        side.story_send(vec![event(MINE)]);
        side.poll(&mut c, 1.0);
        assert!(kinds(c.take()).is_empty());
        // right asks for it (and for a rig port that is not this deck's story)
        assert!(side.hear(&Out::Listen { client: "c7".into(), addresses: s(&[MINE, THEIRS, "/deck:left/scene:x/character:boy/voice:seq.notes"]) }, 2.0));
        side.story_send(vec![event(MINE), event("deck:left/story:chapter:catpope:3/story-25/render#canvas.finished")]);
        side.poll(&mut c, 3.0);
        assert_eq!(kinds(c.take()), ["deck.events"], "only the event asked for goes, to the one who asked");
        // what arrives for the chapter waits; a rig event does not land there
        assert!(side.hear(&Out::Events { client: "c7".into(), events: vec![event(THEIRS), event("/deck:left/scene:x/character:boy/voice:seq.notes")] }, 4.0));
        let taken = side.story_take();
        assert_eq!(taken.len(), 1);
        assert_eq!((taken[0].address.as_str(), taken[0].trail.as_deref()), (THEIRS, Some(["00ff".to_string()].as_slice())));
        assert!(side.story_take().is_empty());
        // an ask not renewed lapses
        side.poll(&mut c, 3.0 + LAPSE_MS);
        side.story_send(vec![event(MINE)]);
        side.poll(&mut c, 4.0 + LAPSE_MS);
        assert!(kinds(c.take()).iter().all(|k| k != "deck.events"));
    }

    /// #1159: a control output is offered like an event slot, its samples go to whoever asked as `control.value`, and
    /// what arrives lands in the value inlets of its address alone
    #[test]
    fn a_continuous_control_crosses_the_wire() {
        const ADDR: &str = "/deck:left/scene:nave/character:bellissimo/cross:lfo.out";
        let mut names = Names::new();
        names.event("music.note").unwrap();
        let got = Arc::new(Mutex::new(Vec::<f32>::new()));
        let g = got.clone();
        let level = Arc::new(std::sync::atomic::AtomicU32::new(0.4f32.to_bits()));
        let r = level.clone();
        let put = |v: f32| r.store(v.to_bits(), std::sync::atomic::Ordering::Relaxed);
        let mut table = FarTable {
            name: Some("left".into()),
            subject: "character.bellissimo".into(),
            names,
            inlets: Vec::new(),
            outlets: Vec::new(),
            value_inlets: vec![FarValueInlet { address: ADDR.into(), push: Box::new(move |v| { g.lock().unwrap().push(v); true }) }],
            value_outlets: vec![FarValueOutlet::new("cross_lfo.out".into(), Box::new(move || Some(f32::from_bits(level.load(std::sync::atomic::Ordering::Relaxed)))))],
            tempo: None,
        };
        assert_eq!(table.addresses(), [ADDR]);
        // the deck offers the control slot the address names – and an unrelated subscription is matched with nothing
        assert_eq!(table.offers(&s(&[ADDR, "/deck:left/scene:nave/character:bellissimo/cross:lfo.nope"])), [(ADDR.to_string(), "cross_lfo.out".to_string())]);
        let mut subs = Subscriptions::default();
        subs.listen("c7", table.offers(&s(&[ADDR])), 0.0);
        let mut out = Vec::new();
        table.drain(&subs, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].0.as_str(), out[0].1.address.as_str(), out[0].1.name.as_str()), ("c7", ADDR, VALUE_EVENT));
        // unchanged: nothing goes out again; a smaller move than VALUE_EPS neither
        put(0.4 + VALUE_EPS / 2.0);
        table.drain(&subs, &mut out);
        assert_eq!(out.len(), 1);
        put(0.4 + VALUE_EPS * 1.5);
        table.drain(&subs, &mut out);
        assert_eq!(out.len(), 2, "moved past VALUE_EPS");
        // a nobody who asked for nothing gets nothing read
        let received: Vec<DeckEvent> = out.iter().map(|(_, e)| e.clone()).collect();
        assert_eq!(table.take(&received), 2, "the value inlet of the address takes the samples");
        assert_eq!(got.lock().unwrap().as_slice(), &[0.4, 0.4 + VALUE_EPS * 1.5]);
        let stray = DeckEvent { address: "/deck:left/scene:nave/character:bellissimo/cross:lfo.other".into(), name: VALUE_EVENT.into(), props: HashMap::from([(VALUE_PROP.into(), 9.0)]), dur_s: None, origin: None, trail: None, rounds: None };
        assert_eq!(table.take(&[stray]), 0, "an unrelated address reaches nobody");
        // a `control.value` never enters an event inlet even if a `listen` names it
        let mut events_only = FarTable {
            name: None,
            subject: String::new(),
            names: table.names,
            inlets: vec![FarInlet { address: ADDR.into(), listen: s(&[VALUE_EVENT]), push: Box::new(|_| panic!("no events")) }],
            outlets: Vec::new(),
            value_inlets: Vec::new(),
            value_outlets: Vec::new(),
            tempo: None,
        };
        assert_eq!(events_only.take(&received), 0);
    }
}
