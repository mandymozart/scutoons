//! One Live session (LIVE.md B.6): its clients, the replay log, the snapshot state (the last `state`, the current cell
//! and the last media preload per outlet, the last instruction per group, the open vote, every deck's being), presence.
//! Synchronous and clock-free – the caller passes `now` (relay time, ms) – so every rule here is a unit test; lib.rs
//! owns the sockets and the timers.
//!
//! The decks' stream (#188 phase 4): `deck.graph` (a deck's being – kept per client, logged, to the conductor) and
//! `deck.values` (only what changed, ≤ 30 / s per deck – more is dropped; folded into the deck's state and never
//! logged – a stream would push the cues out of the replay buffer; to the conductor, and to `to` as well when a deck
//! sets one). Presence names the decks and every sender → receiver route their values took.
//!
//! The scene sync (#195): `scene.sync` (conductor only) goes to the group `decks` – or only the client ids in its
//! `decks` – is logged and kept, so a deck that joins later finds it in its snapshot; a new one forgets the decks'
//! answers to the old one. `deck.synced` (a deck's progress and result) goes to the conductor, is kept per deck for the
//! conductor's snapshot (`synced`), and a deck whose state is ready counts as ready in presence.
//!
//! The tree (#90, SHOW.md §4): each conductor has its own session, on its own relay. A child's relay is a client of its
//! parent's session (role `seat`, its group the seat's id) and holds one client in its own session, the `up` end. Down: the
//! parent's messages reach the child's conductor(s) and nobody else, the conductor decides what comes of them (RULES A1). Up:
//! values and readiness pass on their own, everything else only when the child's conductor sends it. `from` grows a path on
//! the way up (`foyer/c3`).
use std::collections::{BTreeSet, HashMap, VecDeque};

use subtle::ConstantTimeEq;
use protocol::{
    Assign, Cell, CellMode, Cue, DeckQuality, DeckState, DeckSynced, Envelope, Error as ProtocolError, Loose, MediaPreload, Message,
    Flash, Presence, Resume, Role, Roles, Route, SceneSync, SeatState, SeatWord, ShowRole, Snapshot, State, SyncState, Tempo, To, VoteTally,
};
use serde_json::Value;
use std::sync::Arc;
use std::time::Instant;

use crate::cameras::{Cameras, Refused};
use crate::outbox::{Frame, Outbox};
use crate::roles;
use crate::token::Facts;
use crate::vote::OpenVote;

/// B.6: `resume` within the last 500 messages / 5 minutes replays; older gets the snapshot.
pub const REPLAY_MESSAGES: usize = 500;
pub const REPLAY_MS: i64 = 5 * 60 * 1000;
/// B.6: audience messages are rate-limited to 5 / s (a bucket of 5, refilled at 5 / s).
pub const AUDIENCE_RATE: f64 = 5.0;
/// B.6: nicknames are trimmed to 24 characters.
pub const NICK_MAX: usize = 24;
/// #188: a deck's `deck.values` at most 30 / s (a bucket of 15 – a frame's jitter is no reason to drop one).
pub const VALUES_RATE: f64 = 30.0;
const VALUES_BURST: f64 = 15.0;
/// #469: a handheld's `hand.pose` at most 120 / s (a phone's sensor or WebXR frame: 60, some 90 or 120)
pub const POSE_RATE: f64 = 120.0;
const POSE_BURST: f64 = 30.0;
/// #1214: a handheld's `hand.motion` at most 60 / s (the phone page samples at most that)
pub const MOTION_RATE: f64 = 60.0;
const MOTION_BURST: f64 = 15.0;
/// the decks' group (deck-native's space/link.rs, @scutoons/live-deck's client.ts): where a `scene.sync` goes
pub const DECKS: &str = "decks";

/// What the relay knows about one connected client.
#[derive(Debug, Clone)]
pub struct Client {
    pub role: Role,
    pub group: Option<String>,
    pub nick: Option<String>,
    pub ready: bool,
    /// #223: its send queue (outbox.rs) – the latest value wins, ordered messages stay in order
    pub outbox: Arc<Outbox>,
    /// #438: its secret for a `resume` (in its `welcome` only); empty: it cannot be resumed
    pub key: String,
    /// #90: this client is the link to this session's parent (tree.rs): it never sends through `handle`
    pub up: bool,
    bucket: Bucket,
    /// #188: the deck's values stream (#469: a handheld's poses)
    values: Bucket,
    /// #469: a handheld's newest pose (its `t`): one not newer is late and dropped
    pose_t: Option<f64>,
    /// #1214: a handheld's motion stream and its newest sample's `t`
    motion: Bucket,
    motion_t: Option<f64>,
    /// #478: what it says it is (`hello.device`: native, browser, phone …) and the group it joined with – facts a role's
    /// filter tests (roles.rs)
    pub device: Option<String>,
    pub came: Option<String>,
    /// #478: what its proof states (`hello.proof`, checked when it joined: token.rs `proof`) – none for a guest
    pub facts: Facts,
    /// #478: the conductor put it in its role with a lock from above – it cannot leave by itself
    pub locked: bool,
    /// #478: the roles it was last told it may take (a change is told again)
    offered: Option<Vec<ShowRole>>,
    /// whether a conductor is in, as it was last told (a deck only; a change is told again)
    told_conductor: Option<bool>,
    /// the cameras it was last told (a change is told again)
    told_cameras: Option<Vec<protocol::LiveCamera>>,
}

impl Client {
    fn draft_discovery(&self) -> bool {
        self.role == Role::Audience && self.device.as_deref() == Some(protocol::DRAFT_DISCOVERY_DEVICE)
    }

    pub fn new(role: Role, group: Option<String>, nick: Option<String>, outbox: Arc<Outbox>, now: i64) -> Self {
        let bucket = Bucket { tokens: AUDIENCE_RATE, at: now, rate: AUDIENCE_RATE, burst: AUDIENCE_RATE };
        let values = match role {
            // a reader's phone holding a live camera streams its pose like a handheld
            Role::Handheld | Role::Reader => Bucket { tokens: POSE_BURST, at: now, rate: POSE_RATE, burst: POSE_BURST },
            _ => Bucket { tokens: VALUES_BURST, at: now, rate: VALUES_RATE, burst: VALUES_BURST },
        };
        let came = group.clone();
        let motion = Bucket { tokens: MOTION_BURST, at: now, rate: MOTION_RATE, burst: MOTION_BURST };
        Client { role, group, nick, ready: false, outbox, key: String::new(), up: false, bucket, values, pose_t: None, motion, motion_t: None, device: None, came, facts: Facts::default(), locked: false, offered: None, told_conductor: None, told_cameras: None }
    }
}

#[derive(Debug, Clone)]
struct Bucket {
    tokens: f64,
    at: i64,
    /// tokens per second, at most `burst`
    rate: f64,
    burst: f64,
}

impl Bucket {
    fn take(&mut self, now: i64) -> bool {
        let refill = (now - self.at).max(0) as f64 / 1000.0 * self.rate;
        self.tokens = (self.tokens + refill).min(self.burst);
        self.at = now;
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// A routed message kept for `resume`: who sent it to whom, and the message as it went out.
#[derive(Debug)]
struct Logged {
    seq: u64,
    t: i64,
    from: String,
    to: Option<To>,
    frame: Arc<Frame>,
    /// #547: for the open vote's voters only (a vote with a filter) – tested when it is sent and when it is replayed
    voters: bool,
}

/// A client that left – its id can be taken again by a `resume` (its vote stays counted).
#[derive(Debug)]
struct Departed {
    role: Role,
    group: Option<String>,
    key: String,
    at: i64,
}

/// Does `resume` carry the key of the client it names? An id proves nothing: ids are `c<n>`, and most roles need no token.
fn proves(key: &str, resume: &Resume) -> bool {
    !key.is_empty() && resume.key.as_deref().is_some_and(|k| bool::from(key.as_bytes().ct_eq(k.as_bytes())))
}

/// Does a message from `from` addressed `to` reach the client `id` (role, group)? B.6: `to` narrows by role, group,
/// client; missing = everyone the sender may reach – everyone else in the session. A client without a group never
/// matches a group filter; a sender may address itself only by its client id.
pub fn reaches(id: &str, role: Role, group: Option<&str>, from: &str, to: Option<&To>) -> bool {
    let Some(to) = to else { return id != from };
    if let Some(client) = &to.client {
        return client == id;
    }
    if id == from {
        return false;
    }
    to.role.is_none_or(|r| r == role) && to.group.as_deref().is_none_or(|g| group == Some(g))
}

/// #90: does a link of the tree take this message? The `up` end carries what is sent to the role `seat` and what passes on
/// its own; a child's relay in its parent's session only what goes down a tree.
fn link_takes(c: &Client, role_seat: bool, message: &Message) -> bool {
    match c.up {
        true => role_seat || passes_up(message),
        false => goes_down(message),
    }
}

/// #90: values and readiness pass up the tree without the child's conductor (SHOW.md §4: up are values, readiness, events).
fn passes_up(m: &Message) -> bool {
    matches!(m, Message::DeckGraph(_) | Message::DeckValues(_) | Message::DeckSynced(_) | Message::MediaReady(_))
}

/// #90: what goes down a tree: rows, cells, events, the clock, the flash; `panic` because it is `panic`.
fn goes_down(m: &Message) -> bool {
    matches!(m, Message::Seat(_) | Message::Cell(_) | Message::Story(_) | Message::Address(_) | Message::Tempo(_) | Message::Flash(_) | Message::Panic(_))
}

/// #90: what a child's relay may send its parent.
fn comes_up(m: &Message) -> bool {
    passes_up(m) || matches!(m, Message::Story(_) | Message::SeatState(_) | Message::FlashReport(_) | Message::AddressAnswer(_) | Message::Ping(_))
}

/// Who a message reaches, as client ids.
pub fn targets<'a>(clients: impl Iterator<Item = (&'a String, &'a Client)>, from: &str, to: Option<&To>) -> Vec<String> {
    clients.filter(|(id, c)| reaches(id, c.role, c.group.as_deref(), from, to)).map(|(id, _)| id.clone()).collect()
}

/// The kinds only the conductor (or the uplink, which carries the conductor's messages to the hosted relay) may send –
/// B.6: "only conductor-role messages can change state".
fn conductor_only(m: &Message) -> bool {
    matches!(
        m,
        Message::State(_)
            | Message::Cue(_)
            | Message::VoteOpen(_)
            | Message::VoteClose(_)
            | Message::VoteHold(_)
            | Message::Assign(_)
            | Message::Panic(_)
            | Message::MediaPreload(_)
            | Message::Cell(_)
            | Message::Say(_)
            | Message::Line(_)
            | Message::Fx(_)
            | Message::Colour(_)
            | Message::Story(_)
            | Message::Device(_)
            | Message::SceneSync(_)
            | Message::Seat(_)
            | Message::SeatState(_)
            | Message::Flash(_)
            | Message::HandView(_)
            | Message::Address(_)
            | Message::Kick(_)
            | Message::Rename(_)
            | Message::Roles(_)
            | Message::Cameras(_)
            | Message::CameraForce(_)
            | Message::CameraFlash(_)
    )
}

/// The relay's own kinds: no client sends them, except the uplink (the hosted relay's messages come down through it).
fn relay_only(m: &Message) -> bool {
    matches!(
        m,
        Message::Welcome(_)
            | Message::Pong(_)
            | Message::Snapshot(_)
            | Message::Presence(_)
            | Message::VoteTally(_)
            | Message::VoteResult(_)
            | Message::Error(_)
    )
}

/// Trim a nickname to 24 characters; empty or blocklisted (a case-insensitive substring) → none.
pub fn clean_nick(nick: Option<&str>, blocklist: &[String]) -> Option<String> {
    let nick: String = nick?.trim().chars().filter(|c| !c.is_control()).take(NICK_MAX).collect();
    let lower = nick.to_lowercase();
    if nick.is_empty() || blocklist.iter().any(|b| !b.is_empty() && lower.contains(b.as_str())) {
        return None;
    }
    Some(nick)
}

/// The string field `outlet` of a loose payload (cell, say, line, fx, colour, a B.5.2 action's body).
fn outlet_of(p: &Loose) -> Option<String> {
    p.get("outlet").and_then(Value::as_str).map(str::to_owned)
}

fn chapter_toon(chapter: &str) -> Option<&str> {
    let (toon, number) = chapter.strip_prefix("chapter:")?.split_once(':')?;
    if toon.is_empty() || !toon.bytes().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'-') {
        return None;
    }
    number.parse::<u32>().ok()?;
    Some(toon)
}

/// What `handle` asks the caller to do besides delivering: start the vote timer.
#[derive(Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    VoteOpened,
}

#[derive(Default)]
pub struct Session {
    pub seq: u64,
    pub clients: HashMap<String, Client>,
    log: VecDeque<Logged>,
    /// the highest seq dropped from the log – a resume from before it gets the snapshot
    trimmed: u64,
    departed: HashMap<String, Departed>,
    state: Option<State>,
    cells: HashMap<String, Cell>,
    /// the last `media.preload` per outlet (#186: a reconnecting output resolves its cell's media ids with it)
    media: HashMap<String, MediaPreload>,
    say: HashMap<String, Loose>,
    pub vote: Option<OpenVote>,
    /// relay time when the last client left (the session is kept for a resume, then pruned)
    pub empty_since: Option<i64>,
    /// #188: every deck's being (its graph, its latest values) by client id
    decks: HashMap<String, DeckState>,
    /// Hosted draft names are visible only through the per-client toon grant check.
    draft_sources: HashMap<String, protocol::DeckDraft>,
    /// #188: who sent values to whom (sender, receiver)
    routes: BTreeSet<(String, String)>,
    /// `deck.values` dropped over the rate
    pub dropped: u64,
    /// #195: the last `scene.sync` (a deck that joins later gets it in its snapshot)
    sync: Option<SceneSync>,
    /// #195: each deck's last `deck.synced` for it, by client id
    synced: HashMap<String, DeckSynced>,
    /// #220: each deck's last `deck.quality` (its render level, scale, frame time), by client id – in presence
    quality: HashMap<String, DeckQuality>,
    /// #321: the show clock's last anchor (every snapshot but a bridge's) and who sent it – the leader
    tempo: Option<Tempo>,
    leader: Option<String>,
    /// #90: the last word per seat of this session's children, by seat id
    words: HashMap<String, SeatWord>,
    /// #90: each seat's readout, by seat id
    seats: HashMap<String, SeatState>,
    /// #90: the last flash (sent here or come down)
    flash: Option<Flash>,
    /// #471: each deck's and sub conductor's last flash.report by its path, for a conductor that joins later
    reports: HashMap<String, protocol::FlashReport>,
    /// #90: the parent's last word to this subtree
    parent_word: Option<SeatWord>,
    /// #90: this session's link to its parent (`None`: it has none)
    parent_link: Option<bool>,
    /// #478: the conductor's roles (roles.rs)
    roles: Vec<ShowRole>,
    /// #517: the decks that asked for the readers' story (`deck.story`) and when they last did, by client id
    story_asks: HashMap<String, i64>,
    /// #527: the reader who drives the session's story – the newest `reader.drive`; only its `story` goes on
    driver: Option<String>,
    /// the live cameras and who holds each (cameras.rs)
    cameras: Cameras,
}

impl Session {
    fn next_seq(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    /// Stamp `seq` + `from`, deliver by `to`, not kept (a stream: a deck's MIDI outputs, #211). Returns the frame and
    /// how many clients got it.
    fn deliver(&mut self, from: &str, envelope: Envelope) -> (u64, Option<To>, Arc<Frame>, usize) {
        self.deliver_to(from, envelope, false)
    }

    /// `deliver`; with `voters` only to the open vote's voters (#547), whatever `to` says.
    fn deliver_to(&mut self, from: &str, mut envelope: Envelope, voters: bool) -> (u64, Option<To>, Arc<Frame>, usize) {
        envelope.seq = self.next_seq();
        envelope.from = from.to_owned();
        let (seq, to) = (envelope.seq, envelope.to.clone());
        let to_seat = to.as_ref().is_some_and(|t| t.role == Some(Role::Seat));
        let linked: Vec<bool> = self.clients.values().map(|c| c.role != Role::Seat || link_takes(c, to_seat, &envelope.message)).collect();
        let passes = passes_up(&envelope.message);
        let frame = Frame::of(envelope);
        let t = Instant::now();
        let mut delivered = 0;
        for ((id, c), linked) in self.clients.iter().zip(linked) {
            // the `up` end has no group: what passes up on its own goes past `to`
            let reached = if voters { self.is_voter(c) } else { reaches(id, c.role, c.group.as_deref(), from, to.as_ref()) || (c.up && passes) };
            if reached && linked && c.outbox.push(frame.clone(), t) {
                delivered += 1;
            }
        }
        (seq, to, frame, delivered)
    }

    /// Stamp `seq` + `from`, keep it for replay, deliver by `to`. Returns how many clients got it.
    pub fn publish(&mut self, from: &str, envelope: Envelope, now: i64) -> usize {
        self.publish_to(from, envelope, now, false)
    }

    /// `publish`; with `voters` only to the open vote's voters (#547), and so when it is replayed.
    fn publish_to(&mut self, from: &str, envelope: Envelope, now: i64, voters: bool) -> usize {
        let (seq, to, frame, delivered) = self.deliver_to(from, envelope, voters);
        self.log.push_back(Logged { seq, t: now, from: from.to_owned(), to, frame, voters });
        while self.log.len() > REPLAY_MESSAGES || self.log.front().is_some_and(|l| l.t < now - REPLAY_MS) {
            let dropped = self.log.pop_front().expect("non-empty");
            self.trimmed = dropped.seq;
        }
        delivered
    }

    /// A relay-authored message routed like any other (and kept for replay): vote.open, vote.result.
    fn relay_publish(&mut self, message: Message, to: Option<To>, now: i64) -> usize {
        let mut e = Envelope::new("relay", message);
        e.to = to;
        self.publish("relay", e, now)
    }

    /// #547: a relay-authored message to the open vote's voters and nobody else (kept for replay, tested again then).
    fn publish_voters(&mut self, message: Message, now: i64) -> usize {
        self.publish_to("relay", Envelope::new("relay", message), now, true)
    }

    /// Does the logged message `l` reach client `id` (B.6 resume)? Its `to`, and a voters-only one only a voter (#547).
    fn replays(&self, l: &Logged, id: &str, c: &Client) -> bool {
        reaches(id, c.role, c.group.as_deref(), &l.from, l.to.as_ref()) && (!l.voters || self.is_voter(c))
    }

    /// A relay-authored message to exactly one client, not kept (welcome, pong, error, snapshot, presence, tally).
    pub fn send_to(&mut self, id: &str, message: Message) {
        let seq = self.next_seq();
        let envelope = Envelope { seq, ..Envelope::new("relay", message).to(To::client(id)) };
        if let Some(c) = self.clients.get(id) {
            c.outbox.push(Frame::of(envelope), Instant::now());
        }
    }

    fn error(&mut self, id: &str, code: &str, message: &str) {
        self.send_to(id, Message::Error(ProtocolError { code: code.into(), message: message.into() }));
    }

    /// #478: the conductor's roles
    pub fn roles(&self) -> &[ShowRole] {
        &self.roles
    }

    /// #478: every client the roles it may take, with how many are in each – only when that changed for it; a deck
    /// also whether a conductor is in, when that changed for it (a rejoining deck whose conductor is gone waits)
    pub fn tell_roles(&mut self) {
        let here = self.clients.values().any(|c| matches!(c.role, Role::Conductor | Role::Uplink));
        let mut tell = vec![];
        for (id, c) in &self.clients {
            let Some(offer) = roles::offer(self, c) else { continue };
            let conductor = roles::is_deck(c.role).then_some(here);
            let new_offer = c.offered.as_ref() != Some(&offer) && !(c.offered.is_none() && offer.is_empty());
            if new_offer || (conductor.is_some() && c.told_conductor != conductor) {
                tell.push((id.clone(), offer, conductor));
            }
        }
        for (id, offer, conductor) in tell {
            if let Some(c) = self.clients.get_mut(&id) {
                c.offered = Some(offer.clone());
                c.told_conductor = conductor;
            }
            self.send_to(&id, Message::Roles(Roles { roles: offer, conductor }));
        }
    }

    /// A client joins. #478: a group that is a role it may not take is not given (it joins in no role).
    pub fn join(&mut self, id: String, mut client: Client) {
        if client.draft_discovery() {
            client.group = None;
        }
        if let Some(g) = client.group.clone() {
            if self.roles.iter().any(|r| r.id == g && !roles::admits(r.r#for.as_ref(), &client)) {
                client.group = None;
            }
        }
        self.departed.remove(&id);
        self.clients.insert(id, client);
        self.empty_since = None;
    }

    pub fn leave(&mut self, id: &str, now: i64) {
        if let Some(c) = self.clients.remove(id) {
            // #90: a child's relay went away: the seat stays, the parent sees it offline
            if let Some(seat) = c.group.as_ref().filter(|_| c.role == Role::Seat && !c.up) {
                self.seats.entry(seat.clone()).or_default().online = Some(false);
            }
            self.departed.insert(id.to_owned(), Departed { role: c.role, group: c.group, key: c.key, at: now });
        }
        // a deck that left takes its being and its routes along (it sends its graph again when it comes back)
        self.decks.remove(id);
        self.draft_sources.remove(id);
        self.story_asks.remove(id);
        // #527: a driver that left frees the place (a resume claims again, relay.rs `Client::drive`)
        if self.driver.as_deref() == Some(id) {
            self.drive(None, now);
        }
        // a holder that dropped keeps its camera, away, for its return
        if self.cameras.gone(id, now) {
            self.tell_cameras();
        }
        self.synced.remove(id);
        self.reports.remove(id);
        self.quality.remove(id);
        self.routes.retain(|(a, b)| a != id && b != id);
        // the leader left: the last anchor stays (a line goes on), another deck may lead
        if self.leader.as_deref() == Some(id) {
            self.leader = None;
        }
        self.departed.retain(|_, d| d.at >= now - REPLAY_MS);
        if self.clients.is_empty() {
            self.empty_since = Some(now);
        } else {
            self.tell_presence();
            self.tell_roles();
        }
    }

    /// #438: a `resume` with the client's key whose old link the relay has not seen go yet (QUIC to WebSocket and back): that
    /// link is ended and the client counts as left, so `resume` gives the new link its id. Its own leave then finds another
    /// link (`Relay::leave`). Without the key nothing happens to the client it names.
    pub fn take_over(&mut self, resume: &Resume, role: Role, now: i64) {
        let Some(old) = self.clients.get(&resume.client).filter(|c| c.role == role && proves(&c.key, resume)).map(|c| c.outbox.clone()) else { return };
        self.leave(&resume.client, now);
        old.end();
    }

    /// A `resume { client, seq, key }`: may the client take its old id again (it left, same role, its key)? Then `Some(replay)` –
    /// `replay` = whether the missed messages are still in the log (else it gets the snapshot).
    pub fn resume(&self, resume: &Resume, role: Role) -> Option<bool> {
        let d = self.departed.get(&resume.client)?;
        if d.role != role || !proves(&d.key, resume) {
            return None;
        }
        Some(resume.seq >= 0 && resume.seq as u64 >= self.trimmed)
    }

    /// Every deck's being and latest values (the settle, doors/mod.rs).
    pub fn deck_states(&self) -> &HashMap<String, DeckState> {
        &self.decks
    }

    /// The group a resumed client had (its QR's group stays unless the hello names another).
    pub fn departed_group(&self, id: &str) -> Option<String> {
        self.departed.get(id).and_then(|d| d.group.clone())
    }

    /// The logged messages after `seq` that reach the client `id`, in order (B.6 resume).
    pub fn missed(&self, id: &str, after: u64) -> Vec<tokio_tungstenite::tungstenite::Utf8Bytes> {
        let Some(c) = self.clients.get(id) else { return vec![] };
        self.log
            .iter()
            .filter(|l| l.seq > after && self.replays(l, id, c))
            .map(|l| l.frame.text.clone())
            .collect()
    }

    /// Replay `missed` to the client (after its welcome).
    pub fn replay(&mut self, id: &str, after: u64) {
        let Some(c) = self.clients.get(id) else { return };
        let t = Instant::now();
        for l in self.log.iter().filter(|l| l.seq > after && self.replays(l, id, c)) {
            c.outbox.push(l.frame.clone(), t);
        }
    }

    /// May `c` vote in the open vote? #547: a vote with a filter (`where`) – every client that takes a role (decks too) sitting
    /// in a listed group (none listed: any) that passes it with the facts the relay holds (roles.rs `facts`). Without one:
    /// no groups – the audience; groups – audience, performers and musicians in them, never an output.
    fn is_voter(&self, c: &Client) -> bool {
        if c.draft_discovery() { return false; }
        let Some(v) = &self.vote else { return false };
        let group = c.group.as_deref();
        match (&v.open.r#where, &v.open.groups) {
            (Some(f), _) => roles::takes_roles(c.role) && v.admits(group) && protocol::filter::passes(Some(f), &roles::facts(c)),
            (None, None) => c.role == Role::Audience,
            (None, Some(_)) => matches!(c.role, Role::Audience | Role::Performer | Role::Musician) && v.admits(group),
        }
    }

    /// The connected clients that may vote in the open vote.
    fn voter_ids(&self) -> Vec<String> {
        self.clients.iter().filter(|(_, c)| self.is_voter(c)).map(|(id, _)| id.clone()).collect()
    }

    /// Has every connected voter cast (and is the countdown running – a held vote waits)? Then the vote closes
    /// (owner 2026-11-01: "voting closed either every connected device voted or the timer is up").
    fn all_voted(&self) -> bool {
        let Some(v) = self.vote.as_ref().filter(|v| v.held_at.is_none()) else { return false };
        let ids = self.voter_ids();
        !ids.is_empty() && ids.iter().all(|id| v.casts.contains_key(id))
    }

    /// What a client shows now (B.6 snapshot): the conductor (and the uplink) everything; an output / phone its own
    /// outlet's cell and its group's last instruction; the audience the position without the story variables (no
    /// spoilers); the open vote to the conductor (a voter's: `snapshot_of`).
    pub fn snapshot_for(&self, role: Role, group: Option<&str>) -> Snapshot {
        let all = matches!(role, Role::Conductor | Role::Uplink);
        let state = self.state.clone().map(|mut s| {
            if role == Role::Audience {
                s.vars.clear();
                s.inventory = None;
            }
            s
        });
        fn pick<T: Clone>(m: &HashMap<String, T>, all: bool, group: Option<&str>) -> Option<HashMap<String, T>> {
            let picked: HashMap<String, T> = m
                .iter()
                .filter(|(outlet, _)| all || group == Some(outlet.as_str()))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            (!picked.is_empty()).then_some(picked)
        }
        let bridge = role == Role::Bridge;
        // #90: a child's relay finds its word and the clock, a conductor what came down to it and its seats
        let seat = if role == Role::Seat { group.and_then(|g| self.words.get(g).cloned()) } else if all { self.parent_word.clone() } else { None };
        Snapshot {
            state,
            cells: if bridge { None } else { pick(&self.cells, all, group) },
            media: if bridge { None } else { pick(&self.media, all, group) },
            vote: if all { self.vote.as_ref().map(|v| v.open.clone()) } else { None },
            say: if bridge { None } else { pick(&self.say, all, group) },
            decks: if all && !self.decks.is_empty() { Some(self.decks.clone()) } else { None },
            sync: self.sync_for(None, role, group),
            synced: if all && !self.synced.is_empty() { Some(self.synced.clone()) } else { None },
            tempo: if bridge { None } else { self.tempo.clone() },
            seat,
            seats: if all && !self.seats.is_empty() { Some(self.seats.clone()) } else { None },
            // #471: a deck too – one that was not here when the flash went out takes it when it joins (unless left out)
            flash: if all || matches!(role, Role::Seat | Role::Output) { self.flash.clone() } else { None },
            reports: if all && !self.reports.is_empty() { Some(self.reports.clone()) } else { None },
            driver: self.driver_for(role),
            seq: Some(self.seq as i64),
        }
    }

    /// Client `id`'s snapshot: what its role and group show (`snapshot_for`), and the open vote when it is a voter (#547: by
    /// its facts, so a client that does not pass a vote's filter never hears it).
    pub fn snapshot_of(&self, id: &str) -> Snapshot {
        let Some(c) = self.clients.get(id) else { return Snapshot::default() };
        let mut snap = self.snapshot_for(c.role, c.group.as_deref());
        if snap.vote.is_none() && self.is_voter(c) {
            snap.vote = self.vote.as_ref().map(|v| v.open.clone());
        }
        snap
    }

    /// #527: the driving reader as a snapshot shows it – to a reader (also on a resume: lib.rs `join`) and the conductor
    pub fn driver_for(&self, role: Role) -> Option<String> {
        matches!(role, Role::Reader | Role::Conductor | Role::Uplink).then(|| self.driver.clone()).flatten()
    }

    /// #527: `who` drives the session's story from now on (None: nobody) – every reader hears it, kept for a resume (the
    /// reader before hears it was taken over, a newcomer that a claim would take over); the conductor sees it in presence
    fn drive(&mut self, who: Option<String>, now: i64) {
        self.driver.clone_from(&who);
        self.relay_publish(Message::ReaderDrive(protocol::ReaderDrive { driver: who }), Some(To::role(Role::Reader)), now);
    }

    /// #195: the last `scene.sync`, if it reaches this client – the conductor (and the uplink) always, a deck of the
    /// group `decks` when it went to every deck, a listed client by its id (`id`: known at the welcome).
    pub fn sync_for(&self, id: Option<&str>, role: Role, group: Option<&str>) -> Option<SceneSync> {
        let sync = self.sync.as_ref()?;
        let reaches = match &sync.decks {
            _ if matches!(role, Role::Conductor | Role::Uplink) => true,
            None => group == Some(DECKS) && matches!(role, Role::Musician | Role::Performer | Role::Output),
            Some(list) => id.is_some_and(|id| list.iter().any(|d| d == id)),
        };
        reaches.then(|| sync.clone())
    }

    /// B.6 presence to the conductor(s): clients per group (phones and outputs; `-` = no group) and who is ready; each
    /// link but the audience's (#223 – outbox.rs: round trip, rate, values replaced); each deck's render quality (#220).
    pub fn presence(&self) -> Presence {
        let mut groups: HashMap<String, i64> = HashMap::new();
        let mut ready = vec![];
        let mut links = HashMap::new();
        for (id, c) in &self.clients {
            if c.draft_discovery() { continue; }
            if !matches!(c.role, Role::Conductor | Role::Bridge | Role::Uplink | Role::Seat) {
                *groups.entry(c.group.clone().unwrap_or_else(|| "-".into())).or_default() += 1;
            }
            // #223: every link but the audience phones' (hundreds of them; they get cues, not streams)
            if c.role != Role::Audience && !c.up {
                links.insert(id.clone(), c.outbox.quality());
            }
            if c.ready {
                ready.push(id.clone());
            }
        }
        ready.sort();
        let mut decks: Vec<String> = self.decks.keys().cloned().collect();
        decks.sort();
        let routes = self.routes.iter().map(|(from, to)| Route { from: from.clone(), to: to.clone() }).collect();
        let seats = (!self.seats.is_empty()).then(|| self.seats.clone());
        let who = Some(roles::who(self)).filter(|w| !w.is_empty());
        // #527: the linked readers by name, and which one drives
        let readers: HashMap<String, protocol::Present> = self
            .clients
            .iter()
            .filter(|(_, c)| c.role == Role::Reader)
            .map(|(id, c)| (id.clone(), protocol::Present { group: None, nick: c.nick.clone(), device: c.device.clone(), account: None, locked: None }))
            .collect();
        let readers = (!readers.is_empty()).then_some(readers);
        Presence { groups, ready, decks: Some(decks), routes: Some(routes), links: Some(links), quality: Some(self.quality.clone()), seats, parent: self.parent_link, who, readers, driver: self.driver.clone() }
    }

    pub fn tell_presence(&mut self) {
        let p = self.presence();
        for id in self.ids_with_role(Role::Conductor) {
            self.send_to(&id, Message::Presence(p.clone()));
        }
    }

    fn ids_with_role(&self, role: Role) -> Vec<String> {
        let mut ids: Vec<String> = self.clients.iter().filter(|(_, c)| c.role == role).map(|(id, _)| id.clone()).collect();
        ids.sort();
        ids
    }

    /// One message from client `id`: authority, rate limit, fold into the snapshot, votes, the clock's lead, routing.
    /// `lead` = ms added to `at` for timed kinds that come without one (B.6: 50 LAN, 150 hosted).
    pub fn handle(&mut self, id: &str, mut e: Envelope, now: i64, lead: i64) -> After {
        // a camera without a pose for its release time returns to its owner (checked as messages come)
        if self.cameras.expire(now) {
            self.tell_cameras();
        }
        let Some(sender) = self.clients.get_mut(id) else { return After::Nothing };
        let role = sender.role;
        // a camera holder's pose has its own bucket (`hand_pose`)
        let pose = matches!(e.message, Message::HandPose(_));
        if matches!(role, Role::Audience | Role::Reader) && !pose && !sender.bucket.take(now) {
            self.error(id, "rate", "5 messages per second");
            return After::Nothing;
        }
        // Keep private draft messages inside this session, including if they carry a `to` or come from an uplink.
        match e.message {
            Message::DeckDraft(draft) => {
                if matches!(role, Role::Musician | Role::Conductor) && sender.group.as_deref() == Some(DECKS) {
                    if draft.canvases.is_empty() {
                        self.draft_sources.remove(id);
                    } else if chapter_toon(&draft.chapter).is_some() && !draft.deck.is_empty() {
                        self.draft_sources.insert(id.to_owned(), draft);
                    }
                }
                return After::Nothing;
            }
            Message::DeckDraftQuery(query) => {
                let mut drafts = Vec::new();
                if let Some(destination) = chapter_toon(&query.chapter) {
                    drafts.extend(self.draft_sources.iter().filter_map(|(source, draft)| {
                        let toon = chapter_toon(&draft.chapter)?;
                        (source != id && sender.facts.may_read_hosted_draft(&[destination, toon], now / 1000)).then(|| draft.clone())
                    }));
                }
                drafts.sort_by(|a, b| (&a.deck, &a.chapter).cmp(&(&b.deck, &b.chapter)));
                drafts.dedup();
                self.send_to(id, Message::DeckDraftSources(protocol::DeckDraftSources { chapter: query.chapter, drafts }));
                return After::Nothing;
            }
            Message::DeckDraftSources(_) => return After::Nothing,
            _ => {}
        }
        if sender.draft_discovery() && !matches!(e.message, Message::Ping(_)) {
            return After::Nothing;
        }
        if role == Role::Seat {
            self.child_says(id, e, now);
            return After::Nothing;
        }
        // #90: a reader's whole say is its story events, and they are for the conductor (SHOW.md §7); #517: and for each
        // deck whose ask stands (`deck.story`), one copy each, in order, not kept – nobody else. #527: one reader drives
        // at a time – the newest claim (`reader.drive`) wins; another reader's story reaches nobody
        if role == Role::Reader {
            if self.camera_says(id, &e, now) {
                return After::Nothing;
            }
            if !matches!(e.message, Message::Story(_) | Message::Ping(_) | Message::Ready(_) | Message::ReaderDrive(_)) {
                self.error(id, "authority", &format!("a reader does not send {}", e.message.kind()));
                return After::Nothing;
            }
            if matches!(e.message, Message::ReaderDrive(_)) {
                self.drive(Some(id.to_owned()), now);
                self.tell_presence();
                return After::Nothing;
            }
            if matches!(e.message, Message::Story(_)) {
                if self.driver.as_deref() != Some(id) {
                    return After::Nothing;
                }
                let lapse = protocol::LAPSE_MS as i64;
                self.story_asks.retain(|_, at| now - *at < lapse);
                let mut asked: Vec<String> = self.story_asks.keys().cloned().collect();
                asked.sort();
                for deck in asked {
                    self.deliver(id, e.clone().to(To::client(deck)));
                }
                e.to = Some(To::role(Role::Conductor));
                self.publish(id, e, now);
                return After::Nothing;
            }
        }
        // #469: a handheld's whole say is its pose, state and controls, and they are for the conductor (the editor)
        let from_hand = matches!(e.message, Message::HandPose(_) | Message::HandMotion(_) | Message::HandState(_) | Message::HandRecord(_) | Message::HandRecenter(_));
        if role == Role::Handheld {
            if !(from_hand || matches!(e.message, Message::Ping(_) | Message::Ready(_))) {
                self.error(id, "authority", &format!("a handheld does not send {}", e.message.kind()));
                return After::Nothing;
            }
            if from_hand {
                // #1214: its motion is for the decks too
                if matches!(e.message, Message::HandMotion(_)) {
                    self.hand_motion(id, e, now);
                    return After::Nothing;
                }
                e.to = Some(To::role(Role::Conductor));
                if matches!(e.message, Message::HandPose(_)) {
                    self.hand_pose(id, e, now);
                } else {
                    self.publish(id, e, now);
                }
                return After::Nothing;
            }
        } else if from_hand {
            self.error(id, "authority", &format!("only a handheld sends {}", e.message.kind()));
            return After::Nothing;
        }
        if matches!(e.message, Message::CameraClaim(_) | Message::CameraLeave(_)) {
            self.error(id, "authority", "only a reader takes a camera");
            return After::Nothing;
        }
        // #527: who drives is the relay's word to the readers; only a reader claims
        if matches!(e.message, Message::ReaderDrive(_)) {
            self.error(id, "authority", "only a reader drives the story");
            return After::Nothing;
        }
        let uplink = role == Role::Uplink;
        // #478: a deck takes a role itself, and says its own name
        if !(role == Role::Conductor || uplink) {
            if let Message::Assign(a) = &e.message {
                let a = a.clone();
                self.take_role(id, &a);
                return After::Nothing;
            }
            if let Message::Rename(r) = &e.message {
                if r.client != id {
                    self.error(id, "authority", "a client renames only itself");
                } else if let Some(c) = self.clients.get_mut(id) {
                    c.nick = (!r.nick.is_empty()).then(|| r.nick.clone());
                    self.tell_presence();
                }
                return After::Nothing;
            }
        }
        if conductor_only(&e.message) && !(role == Role::Conductor || uplink) {
            self.error(id, "authority", &format!("only the conductor sends {}", e.message.kind()));
            return After::Nothing;
        }
        if relay_only(&e.message) && !uplink {
            self.error(id, "authority", &format!("{} comes from the relay", e.message.kind()));
            return After::Nothing;
        }
        if self.conductor_cameras(id, &e.message, now) {
            return After::Nothing;
        }
        if matches!(e.message, Message::Devices(_) | Message::DeviceIn(_)) && role != Role::Bridge {
            self.error(id, "authority", "only the bridge sends device input");
            return After::Nothing;
        }
        if matches!(e.message, Message::DeckGraph(_) | Message::DeckValues(_) | Message::DeckSynced(_) | Message::DeckQuality(_) | Message::DeckMidi(_)) && matches!(role, Role::Audience | Role::Bridge) {
            self.error(id, "authority", "only a deck streams a being");
            return After::Nothing;
        }
        // #321: the show clock has one leader – the conductor whenever it sends, a deck while no other connected client leads
        if matches!(e.message, Message::Tempo(_)) {
            if matches!(role, Role::Audience | Role::Bridge) {
                self.error(id, "authority", "only a deck or the conductor leads the show clock");
                return After::Nothing;
            }
            let other = self.leader.as_deref().filter(|l| *l != id && self.clients.contains_key(*l)).map(str::to_owned);
            if let Some(l) = other.filter(|_| !(role == Role::Conductor || uplink)) {
                self.error(id, "tempo", &format!("{l} leads the show clock"));
                return After::Nothing;
            }
        }

        // B.6 clock: an effect without `at` happens `lead` ms from now, so every client can play it together
        let timed = matches!(
            e.message,
            Message::Cue(_)
                | Message::Cell(_)
                | Message::Say(_)
                | Message::Line(_)
                | Message::Fx(_)
                | Message::Colour(_)
                | Message::Story(_)
                | Message::Panic(_)
                | Message::Device(_)
                | Message::Tempo(_)
                | Message::Seat(_)
        );
        if timed && e.at.is_none() {
            e.at = Some(now + lead);
        }
        if let Message::Device(d) = &mut e.message {
            d.at = d.at.or(e.at);
        }
        // the anchor's moment: its own, else the envelope's (a leader that sends none says "lead ms from now")
        if let Message::Tempo(t) = &mut e.message {
            t.at = t.at.or(e.at);
        }

        match &e.message {
            Message::Ping(p) => {
                let pong = protocol::Pong { t0: p.t0, t1: now };
                self.send_to(id, Message::Pong(pong));
            }
            Message::Hello(_) => self.error(id, "hello", "already joined"),
            Message::State(s) => {
                self.state = Some(s.clone());
                self.publish(id, e, now);
            }
            Message::Cell(c) => {
                self.cells.insert(c.outlet.clone(), c.cell.clone());
                if e.to.is_none() {
                    // #90: `foyer/wall` is the outlet `wall` of the child in the seat `foyer`
                    e.to = Some(match c.outlet.split_once('/') {
                        Some((seat, _)) => To::role_group(Role::Seat, seat),
                        None => To::group(c.outlet.clone()),
                    });
                }
                self.publish(id, e, now);
            }
            Message::Say(p) | Message::Line(p) | Message::Fx(p) | Message::Colour(p) | Message::Story(p) => {
                let outlet = outlet_of(p);
                if let (Message::Say(p), Some(o)) = (&e.message, &outlet) {
                    self.say.insert(o.clone(), p.clone());
                }
                if e.to.is_none() {
                    e.to = outlet.map(To::group);
                }
                self.publish(id, e, now);
            }
            Message::MediaPreload(m) => {
                self.media.insert(m.outlet.clone(), m.clone());
                if e.to.is_none() {
                    e.to = Some(To::group(m.outlet.clone()));
                }
                self.publish(id, e, now);
            }
            Message::Cue(c) if e.to.is_none() => {
                let c = c.clone();
                self.split_cue(id, &e, c, now);
            }
            Message::Panic(p) => {
                if p.black == Some(true) {
                    for cell in self.cells.values_mut() {
                        *cell = Cell { mode: CellMode::Black, layers: None, of: None, send: None };
                    }
                    self.say.clear();
                }
                self.publish(id, e, now);
            }
            Message::Device(_) => {
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Bridge));
                }
                self.publish(id, e, now);
            }
            Message::VoteOpen(v) => {
                if v.options.is_empty() || self.vote.is_some() {
                    let why = if v.options.is_empty() { "a vote needs options" } else { "a vote is open" };
                    self.error(id, "vote", why);
                    return After::Nothing;
                }
                let v = v.clone();
                let groups = v.groups.clone();
                self.vote = Some(OpenVote::new(v.clone(), now));
                // the conductor(s) see the vote open too (a second screen, a reload: the panel follows the relay)
                self.relay_publish(Message::VoteOpen(v.clone()), Some(To::role(Role::Conductor)), now);
                match groups {
                    // #547: a vote with a filter goes to its voters only – nobody hears it to ask "does this concern me"
                    _ if v.r#where.is_some() => {
                        self.publish_voters(Message::VoteOpen(v), now);
                    }
                    Some(gs) => {
                        for g in gs {
                            self.relay_publish(Message::VoteOpen(v.clone()), Some(To::group(g)), now);
                        }
                    }
                    None => {
                        self.relay_publish(Message::VoteOpen(v), Some(To::role(Role::Audience)), now);
                    }
                }
                return After::VoteOpened;
            }
            Message::VoteCast(c) => {
                let (voter, group) = self.clients.get(id).map_or((false, None), |c| (self.is_voter(c), c.group.clone()));
                let Some(vote) = self.vote.as_mut().filter(|v| v.open.vote == c.vote) else {
                    self.error(id, "vote", "no such vote open");
                    return After::Nothing;
                };
                if !voter || c.option < 0 || c.option as usize >= vote.open.options.len() {
                    self.error(id, "vote", "not a voter / no such option");
                    return After::Nothing;
                }
                vote.casts.insert(id.to_owned(), (c.option as usize, group));
                if vote.reached().is_some() || self.all_voted() {
                    self.close_vote(None, now);
                }
            }
            Message::VoteHold(h) => {
                if let Some(v) = self.vote.as_mut().filter(|v| v.open.vote == h.vote) {
                    v.hold(h.hold, now);
                } else {
                    self.error(id, "vote", "no such vote open");
                }
            }
            Message::VoteClose(c) => {
                if self.vote.as_ref().is_some_and(|v| v.open.vote == c.vote) {
                    let o = c.r#override.filter(|&o| o >= 0).map(|o| o as usize);
                    self.close_vote(o, now);
                } else {
                    self.error(id, "vote", "no such vote open");
                }
            }
            Message::Assign(a) => {
                let a = a.clone();
                self.assign(&a);
            }
            Message::Kick(k) => {
                let client = k.client.clone();
                self.send_to(&client, Message::Error(ProtocolError { code: "kicked".into(), message: "the conductor removed you".into() }));
                if let Some(c) = self.clients.get(&client).filter(|c| !c.up) {
                    c.outbox.end();
                }
            }
            Message::Rename(r) => {
                if let Some(c) = self.clients.get_mut(&r.client) {
                    c.nick = (!r.nick.is_empty()).then(|| r.nick.clone());
                }
                e.to = Some(To::client(r.client.clone()));
                self.publish(id, e, now);
                self.tell_presence();
            }
            Message::Roles(r) => {
                // #478: kept for the session (how many are in each is the relay's count), each client told what it may take
                self.roles = r.roles.iter().map(|x| ShowRole { here: None, ..x.clone() }).collect();
                self.tell_roles();
            }
            Message::Ready(_) => {
                if let Some(c) = self.clients.get_mut(id) {
                    c.ready = true;
                }
                self.tell_presence();
            }
            Message::MediaReady(m) => {
                // #186: an output's preload answer – ready (for presence) once nothing is missing; the details to the
                // conductor (its ready light per outlet)
                let complete = m.missing.is_empty();
                if let Some(c) = self.clients.get_mut(id) {
                    c.ready = complete;
                }
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Conductor));
                }
                self.publish(id, e, now);
                self.tell_presence();
            }
            Message::DeckGraph(g) => {
                self.decks.insert(id.to_owned(), DeckState { graph: g.clone(), values: HashMap::new(), mood: None });
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Conductor));
                }
                self.publish(id, e, now);
                self.tell_presence();
            }
            Message::DeckValues(_) => self.deck_values(id, e, now),
            Message::HandView(_) => {
                // #469: the editor's word to its phones – kept in the log, so a phone that resumes has the latest
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Handheld));
                }
                self.publish(id, e, now);
            }
            Message::Tempo(t) => {
                // #321: kept for the snapshot (a deck joining later follows at once), to everyone else
                self.tempo = Some(t.clone());
                self.leader = Some(id.to_owned());
                self.publish(id, e, now);
            }
            Message::Seat(w) => {
                self.words.insert(w.seat.clone(), w.clone());
                if e.to.is_none() {
                    e.to = Some(To::role_group(Role::Seat, w.seat.clone()));
                }
                self.publish(id, e, now);
            }
            Message::Flash(f) => {
                self.flash = Some(f.clone());
                self.publish(id, e, now);
            }
            Message::FlashReport(_) | Message::AddressAnswer(_) => {
                if let Message::FlashReport(r) = &e.message {
                    self.reports.insert(id.to_owned(), r.clone());
                }
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Conductor));
                }
                self.publish(id, e, now);
            }
            Message::SceneSync(sync) => {
                let sync = sync.clone();
                self.scene_sync(id, e, sync, now);
            }
            Message::DeckSynced(d) => {
                // #195: a deck's answer – kept for the conductor's snapshot (when it answers the sync the relay keeps),
                // ready in presence once everything is there; to the conductor
                let ready = d.state == SyncState::Ready;
                if self.sync.as_ref().is_none_or(|s| s.scene == d.scene) {
                    self.synced.insert(id.to_owned(), d.clone());
                }
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Conductor));
                }
                self.publish(id, e, now);
                let changed = self.clients.get_mut(id).is_some_and(|c| std::mem::replace(&mut c.ready, ready) != ready);
                if changed {
                    self.tell_presence();
                }
            }
            Message::DeckQuality(q) => {
                // #220: kept, not logged or forwarded – the conductor sees it in presence (sent again when it changed;
                // a deck reports at most every 2 s unless its level changes)
                if self.quality.get(id) != Some(q) {
                    self.quality.insert(id.to_owned(), q.clone());
                    self.tell_presence();
                }
            }
            Message::DeckMidi(_) => {
                // #211: a deck's parameters as MIDI – to the conductor (and `to`), in order, never replayed
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Conductor));
                }
                self.deliver(id, e);
            }
            Message::DeckListen(_) | Message::DeckEvents(_) => {
                // #442: a deck's far asks and the events answering them – to `to` (the decks' group, one subscriber), in
                // order, never logged or replayed; the relay reads no address
                if e.to.is_none() {
                    e.to = Some(To::group(DECKS));
                }
                self.deliver(id, e);
            }
            Message::DeckStory(_) => {
                // #517: a deck's playing scene listens to the readers' story: the ask stands until it lapses (`LAPSE_MS`)
                // or the deck leaves; it goes nowhere
                if self.clients.get(id).is_some_and(|c| c.group.as_deref() == Some(DECKS)) {
                    self.story_asks.insert(id.to_owned(), now);
                } else {
                    self.error(id, "authority", "only a deck (the group decks) asks for the story");
                }
            }
            Message::React(_) | Message::Pickup(_) | Message::Devices(_) | Message::DeviceIn(_) => {
                // to the conductor (B.6: pickups are checked against the API there, like the reader does – TODO with
                // the session API; reacts feed its meter; device input is mapped to actions there)
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Conductor));
                }
                self.publish(id, e, now);
            }
            _ => {
                self.publish(id, e, now);
            }
        }
        After::Nothing
    }

    /// #188: a deck's values – over the rate: dropped; folded into its state; delivered (not logged) to the
    /// conductor(s) and to `to`; a new sender → receiver pair is a new route (presence).
    fn deck_values(&mut self, id: &str, mut e: Envelope, now: i64) {
        let Some(c) = self.clients.get_mut(id) else { return };
        if !c.values.take(now) {
            self.dropped += 1;
            return;
        }
        let Message::DeckValues(v) = &e.message else { return };
        let Some(deck) = self.decks.get_mut(id) else {
            self.error(id, "deck", "deck.graph first");
            return;
        };
        for (path, x) in &v.values {
            deck.values.insert(path.clone(), x.clone());
        }
        if v.mood.is_some() {
            deck.mood.clone_from(&v.mood);
        }
        e.seq = self.next_seq();
        e.from = id.to_owned();
        let to = e.to.clone();
        let frame = Frame::of(e);
        let t = Instant::now();
        let mut new_route = false;
        for (cid, c) in &self.clients {
            // #90: up the tree as well; a route is between this session's own clients
            if c.up {
                c.outbox.push(frame.clone(), t);
                continue;
            }
            if c.role == Role::Seat {
                continue;
            }
            let addressed = to.is_some() && reaches(cid, c.role, c.group.as_deref(), id, to.as_ref());
            if (addressed || (c.role == Role::Conductor && cid != id)) && c.outbox.push(frame.clone(), t) {
                new_route |= self.routes.insert((id.to_owned(), cid.clone()));
            }
        }
        if new_route {
            self.tell_presence();
        }
    }

    /// a reader's camera words – Some: handled. A claim (refused when the camera's filter does not admit the phone,
    /// or a resume another phone overtook), Leave; and while it holds a camera its pose, state, Recenter and Record go to
    /// the conductor and the decks (an external pose source of deck-space's camera), and #1214 its motion samples too.
    fn camera_says(&mut self, id: &str, e: &Envelope, now: i64) -> bool {
        match &e.message {
            Message::CameraClaim(c) => {
                let Some(client) = self.clients.get(id) else { return true };
                let admitted = self.cameras.def(&c.camera).is_none_or(|d| roles::admits(d.r#for.as_ref(), client));
                if !admitted {
                    self.error(id, "camera", "this camera is not open to you");
                    return true;
                }
                let nick = client.nick.clone();
                match self.cameras.claim(id, &c.key, nick, &c.camera, c.resume == Some(true), now) {
                    Ok(()) => {
                        if let Some(settings) = self.cameras.last_flash(&c.camera).cloned() {
                            self.send_to(id, Message::CameraFlash(protocol::CameraFlash { camera: c.camera.clone(), settings }));
                        }
                    }
                    Err(Refused::Unknown) => self.error(id, "camera", "no such camera"),
                    // it learns who holds it now from the list, told again
                    Err(Refused::TakenOver) => {
                        if let Some(c) = self.clients.get_mut(id) {
                            c.told_cameras = None;
                        }
                    }
                }
                self.tell_cameras();
                true
            }
            Message::CameraLeave(c) => {
                if self.cameras.leave(id, &c.camera) {
                    self.tell_cameras();
                }
                true
            }
            Message::HandPose(_) | Message::HandState(_) | Message::HandRecenter(_) | Message::HandRecord(_) => {
                let pose = matches!(e.message, Message::HandPose(_));
                let held = if pose { self.cameras.pose(id, now).is_some() } else { self.cameras.held_by(id).is_some() };
                if !held {
                    // a phone that holds no camera (any more): its pose goes nowhere, quietly – a take-over races its stream
                    return true;
                }
                let to = self.decks_and_conductors();
                if pose {
                    if self.fresh_pose(id, e, now) {
                        for t in to {
                            self.deliver(id, e.clone().to(To::client(t)));
                        }
                    }
                } else {
                    for t in to {
                        self.deliver(id, e.clone().to(To::client(t)));
                    }
                }
                true
            }
            // #1214: the phone that holds a camera sends its motion the way it sends its pose. A reader without a
            // camera falls through to the reader branch's refusal, so U11's rule still names it.
            Message::HandMotion(_) => {
                if self.cameras.held_by(id).is_none() {
                    return false;
                }
                self.hand_motion(id, e.clone(), now);
                true
            }
            _ => false,
        }
    }

    /// the conductor's camera words – true: handled. Its cameras, a forced assignment (the forced phone gets its
    /// camera's flash), a flash to a camera's holder (kept for the next).
    fn conductor_cameras(&mut self, id: &str, m: &Message, now: i64) -> bool {
        match m {
            Message::Cameras(c) => {
                self.cameras.set(c.cameras.clone());
                self.tell_cameras();
            }
            Message::CameraForce(f) if f.client.is_empty() && !f.camera.is_empty() => {
                let mut phones: Vec<&String> = self
                    .clients
                    .iter()
                    .filter(|(k, c)| c.role == Role::Reader && self.cameras.held_by(k).is_some_and(|h| h != f.camera) && protocol::filter::passes(f.r#where.as_ref(), &roles::facts(c)))
                    .map(|(k, _)| k)
                    .collect();
                phones.sort();
                match phones.first().map(|p| p.to_string()) {
                    Some(client) => return self.conductor_cameras(id, &Message::CameraForce(protocol::CameraForce { client, camera: f.camera.clone(), r#where: None }), now),
                    None => self.error(id, "camera", "no phone with another camera passes the filter"),
                }
            }
            Message::CameraForce(f) => match self.cameras.force(&f.client, &f.camera, now) {
                Ok(()) => {
                    if let Some(settings) = self.cameras.last_flash(&f.camera).cloned() {
                        self.send_to(&f.client, Message::CameraFlash(protocol::CameraFlash { camera: f.camera.clone(), settings }));
                    }
                    self.tell_cameras();
                }
                Err(why) => self.error(id, "camera", why),
            },
            Message::CameraFlash(f) => match self.cameras.flash(&f.camera, f.settings.clone()) {
                Some(holder) => self.send_to(&holder, m.clone()),
                None if self.cameras.def(&f.camera).is_none() => self.error(id, "camera", "no such camera"),
                None => {}
            },
            _ => return false,
        }
        true
    }

    /// every client the cameras it sees, with who holds each – only when that changed for it: the conductor every
    /// camera with its filter, a deck every camera, a reader those it may take.
    pub fn tell_cameras(&mut self) {
        let mut tell = vec![];
        for (id, c) in &self.clients {
            let (all, filter) = match c.role {
                Role::Conductor | Role::Uplink => (true, true),
                Role::Output | Role::Performer | Role::Musician => (true, false),
                Role::Reader => (false, false),
                _ => continue,
            };
            let view = self.cameras.view(all, filter, |cam| roles::admits(cam.r#for.as_ref(), c));
            if c.told_cameras.as_ref() != Some(&view) && !(c.told_cameras.is_none() && view.is_empty() && self.cameras.is_empty()) {
                tell.push((id.clone(), view));
            }
        }
        for (id, view) in tell {
            if let Some(c) = self.clients.get_mut(&id) {
                c.told_cameras = Some(view.clone());
            }
            self.send_to(&id, Message::Cameras(protocol::Cameras { cameras: view }));
        }
    }

    /// #469 a pose is 3 + 4 finite numbers (else refused) newer than this client's last and within its rate
    fn fresh_pose(&mut self, id: &str, e: &Envelope, now: i64) -> bool {
        let Message::HandPose(p) = &e.message else { return false };
        let finite = |v: &[f64], n: usize| v.len() == n && v.iter().all(|x| x.is_finite());
        if !(p.t.is_finite() && finite(&p.p, 3) && finite(&p.q, 4)) {
            self.error(id, "pose", "a pose is t, p (3 numbers) and q (4 numbers)");
            return false;
        }
        let Some(c) = self.clients.get_mut(id) else { return false };
        if c.pose_t.is_some_and(|t| p.t <= t) {
            return false;
        }
        if !c.values.take(now) {
            self.dropped += 1;
            return false;
        }
        c.pose_t = Some(p.t);
        true
    }

    /// #469: a handheld's pose – not 3 + 4 finite numbers: refused; not newer than its last one (a datagram overtaken)
    /// or over the rate: dropped; to the conductor(s), latest wins (outbox.rs), never logged.
    fn hand_pose(&mut self, id: &str, e: Envelope, now: i64) {
        if self.fresh_pose(id, &e, now) {
            self.deliver(id, e);
        }
    }

    /// #1214: a handheld's motion – malformed: refused; not newer than its last or over the rate: dropped; to every deck
    /// and conductor, latest wins (outbox.rs), never logged.
    fn hand_motion(&mut self, id: &str, e: Envelope, now: i64) {
        let Message::HandMotion(m) = &e.message else { return };
        if !m.well_formed() {
            self.error(id, "motion", "motion is t, a status and, while live, its 10 finite numbers");
            return;
        }
        let t = m.t;
        let Some(c) = self.clients.get_mut(id) else { return };
        if c.motion_t.is_some_and(|last| t <= last) {
            return;
        }
        if !c.motion.take(now) {
            self.dropped += 1;
            return;
        }
        c.motion_t = Some(t);
        for to in self.decks_and_conductors() {
            self.deliver(id, e.clone().to(To::client(to)));
        }
    }

    /// who takes a phone's stream: the conductors (and the link up) and every deck, in id order
    fn decks_and_conductors(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.clients.iter().filter(|(_, c)| matches!(c.role, Role::Conductor | Role::Uplink | Role::Output | Role::Performer | Role::Musician)).map(|(k, _)| k.clone()).collect();
        ids.sort();
        ids
    }

    /// #90: a child's relay (role `seat`, its group the seat's id) said something: to this session's conductor(s), `from` a
    /// path that starts with the seat. What is kept is kept per seat. Never touches this session's own decks or clock.
    fn child_says(&mut self, id: &str, mut e: Envelope, now: i64) {
        if !comes_up(&e.message) {
            self.error(id, "authority", &format!("a seat does not send {}", e.message.kind()));
            return;
        }
        if let Message::Ping(p) = &e.message {
            let pong = protocol::Pong { t0: p.t0, t1: now };
            self.send_to(id, Message::Pong(pong));
            return;
        }
        let seat = self.clients.get(id).and_then(|c| c.group.clone()).unwrap_or_else(|| id.to_owned());
        let from = format!("{seat}/{}", e.from);
        e.to = Some(To::role(Role::Conductor));
        if let Message::FlashReport(r) = &e.message {
            self.reports.insert(from.clone(), r.clone());
        }
        match &e.message {
            Message::SeatState(state) => {
                let mut state = state.clone();
                state.online = Some(true);
                self.seats.insert(seat, state);
                self.publish(&from, e, now);
                self.tell_presence();
            }
            // not folded (a deck's being is this session's own), and never logged: a stream
            Message::DeckValues(_) => {
                self.deliver(&from, e);
            }
            _ => {
                self.publish(&from, e, now);
            }
        }
    }

    /// #90: a message that came down the link from the parent's relay: to this session's conductor(s) and nobody else – what
    /// comes of it is theirs to decide (the word, the lock, the own clock). What must survive a reboot is kept.
    pub fn parent_says(&mut self, mut e: Envelope, now: i64) {
        match &e.message {
            Message::Seat(w) => self.parent_word = Some(w.clone()),
            Message::Flash(f) => self.flash = Some(f.clone()),
            _ => {}
        }
        e.to = Some(To::role(Role::Conductor));
        self.publish(protocol::PARENT, e, now);
    }

    /// #90: the parent's last word to this subtree.
    pub fn parent_word(&self) -> Option<&SeatWord> {
        self.parent_word.as_ref()
    }

    /// #90: the parent link came up or went away. Nothing else happens: whoever plays keeps playing.
    pub fn parent_online(&mut self, online: bool) {
        self.parent_link = Some(online);
        self.tell_presence();
    }

    /// #195: the conductor's push – logged and kept (the snapshot of a deck that joins later), the decks' answers to the
    /// one before forgotten; to the group `decks`, or one copy per listed client id. An explicit `to` is kept as it is.
    fn scene_sync(&mut self, from: &str, mut e: Envelope, sync: SceneSync, now: i64) {
        let list = |v: &Option<Vec<String>>, none: &str| v.as_ref().map_or_else(|| none.to_string(), |v| v.join(","));
        tracing::info!(
            scene = sync.scene.as_str(),
            sets = list(&sync.sets, "").as_str(),
            characters = list(&sync.characters, "").as_str(),
            decks = list(&sync.decks, "all").as_str(),
            "scene.sync from {from}"
        );
        for id in self.synced.keys() {
            if let Some(c) = self.clients.get_mut(id) {
                c.ready = false;
            }
        }
        let had = !self.synced.is_empty();
        self.synced.clear();
        self.sync = Some(sync.clone());
        match (&e.to, &sync.decks) {
            (None, Some(ids)) => {
                for id in ids {
                    let mut part = Envelope::new(from, Message::SceneSync(sync.clone()));
                    part.to = Some(To::client(id.clone()));
                    self.publish(from, part, now);
                }
            }
            _ => {
                if e.to.is_none() {
                    e.to = Some(To::group(DECKS));
                }
                self.publish(from, e, now);
            }
        }
        if had {
            self.tell_presence();
        }
    }

    /// B.6 cue: "the relay splits actions per outlet → `to`". A B.5.2 action is `{ <verb>: { outlet, … } }` (or a
    /// flat `{ outlet, … }`); actions per outlet go to that outlet's group, actions without one to everyone.
    fn split_cue(&mut self, from: &str, e: &Envelope, cue: Cue, now: i64) {
        let mut by_outlet: Vec<(Option<String>, Vec<Loose>)> = vec![];
        for action in cue.actions {
            let outlet = outlet_of(&action).or_else(|| action.values().find_map(|v| v.as_object().and_then(outlet_of)));
            if let Some(Value::Object(say)) = action.get("say") {
                if let Some(o) = &outlet {
                    self.say.insert(o.clone(), say.clone());
                }
            }
            match by_outlet.iter_mut().find(|(o, _)| *o == outlet) {
                Some((_, list)) => list.push(action),
                None => by_outlet.push((outlet, vec![action])),
            }
        }
        if by_outlet.is_empty() {
            by_outlet.push((None, vec![]));
        }
        for (outlet, actions) in by_outlet {
            let mut part = Envelope::new(from, Message::Cue(Cue { id: cue.id.clone(), actions }));
            part.at = e.at;
            part.to = outlet.map(To::group);
            self.publish(from, part, now);
        }
    }

    fn close_vote(&mut self, override_option: Option<usize>, now: i64) {
        if let Some(v) = self.vote.take() {
            let result = v.decide(override_option);
            self.relay_publish(Message::VoteResult(result), None, now);
        }
    }

    /// B.6 assign: move a client to another group – it gets the assign and its new snapshot; the conductor presence.
    /// #478: "" = no group (no role); `lock` from the conductor holds it there (a lock from above), any other assign frees it.
    fn assign(&mut self, a: &Assign) {
        let Some(c) = self.clients.get_mut(&a.client) else { return };
        c.group = (!a.group.is_empty()).then(|| a.group.clone());
        c.locked = a.lock == Some(true);
        self.send_to(&a.client, Message::Assign(a.clone()));
        let snapshot = self.snapshot_of(&a.client);
        self.send_to(&a.client, Message::Snapshot(snapshot));
        self.tell_presence();
        self.tell_roles();
    }

    /// #478: a deck's own `assign` – itself, into a role it may take or none, unless the conductor locked it
    fn take_role(&mut self, id: &str, a: &Assign) {
        let Some(c) = self.clients.get(id) else { return };
        match roles::refusal(self, id, c, &a.client, &a.group, a.lock) {
            Some(why) => self.error(id, "role", why),
            None => self.assign(a),
        }
    }

    /// Every 250 ms while a vote is open: the tally to the conductor (with the counts per group and how many devices
    /// are expected) and – when the vote shows it – to each voter who has voted, never before (owner 2026-11-01); closes
    /// the vote when its countdown ran out or every connected voter has cast. Returns whether a vote is still open.
    pub fn tick(&mut self, now: i64) -> bool {
        let Some(v) = &self.vote else { return false };
        if v.expired(now) || self.all_voted() {
            self.close_vote(None, now);
            return false;
        }
        let voters = self.voter_ids();
        let tally = VoteTally {
            vote: v.open.vote.clone(),
            counts: v.counts(),
            voters: v.casts.len() as i64,
            left: v.left(now),
            paused: v.held_at.is_some().then_some(true),
            groups: None,
            expected: None,
        };
        let conductor = VoteTally { groups: Some(v.group_counts()), expected: Some(voters.len() as i64), ..tally.clone() };
        let to_voters: Vec<String> = if v.open.show == Some(true) {
            voters.into_iter().filter(|id| v.casts.contains_key(id)).collect()
        } else {
            Vec::new()
        };
        for id in self.ids_with_role(Role::Conductor) {
            self.send_to(&id, Message::VoteTally(conductor.clone()));
        }
        for id in to_voters {
            self.send_to(&id, Message::VoteTally(tally.clone()));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::{CellChange, MediaItem, MediaReady, Panic, VoteCast, VoteClose, VoteHold, VoteHow, VoteOpen, VoteRule};

    struct Room {
        s: Session,
        rx: HashMap<String, Arc<Outbox>>,
    }

    impl Room {
        fn new() -> Room {
            Room { s: Session::default(), rx: HashMap::new() }
        }

        fn add(&mut self, id: &str, role: Role, group: Option<&str>) {
            let outbox = Outbox::new();
            self.s.join(id.into(), Client::new(role, group.map(str::to_owned), None, outbox.clone(), 0));
            self.rx.insert(id.into(), outbox);
        }

        fn inbox(&mut self, id: &str) -> Vec<Envelope> {
            self.rx[id].drain().iter().map(|t| serde_json::from_str(t).unwrap()).collect()
        }

        fn kinds(&mut self, id: &str) -> Vec<&'static str> {
            self.inbox(id).iter().map(|e| e.message.kind()).collect()
        }

        fn send(&mut self, id: &str, m: Message, now: i64) -> After {
            self.s.handle(id, Envelope::new("", m), now, 50)
        }

        fn drain(&mut self) {
            let ids: Vec<String> = self.rx.keys().cloned().collect();
            for id in ids {
                self.inbox(&id);
            }
        }
    }

    fn room() -> Room {
        let mut r = Room::new();
        r.add("cond", Role::Conductor, None);
        r.add("outL", Role::Output, Some("left"));
        r.add("outR", Role::Output, Some("right"));
        r.add("a1", Role::Audience, Some("left"));
        r.add("a2", Role::Audience, Some("left"));
        r.add("a3", Role::Audience, Some("right"));
        r.add("bridge", Role::Bridge, None);
        r
    }

    #[test]
    fn hosted_draft_names_go_only_to_the_requester_with_both_toon_grants() {
        use protocol::{DeckDraft, DeckDraftCanvas, DeckDraftQuery, DeckDraftSources};

        let mut r = room();
        r.add("host", Role::Musician, Some(DECKS));
        let secret = b"synthetic-draft-scope";
        let signed = |role: &str, all: bool, toons: &[&str]| {
            let token = crate::token::sign(secret, &serde_json::json!({
                "session": "TEST", "exp": 20,
                "facts": { "account": [role], "draft_toons": { "all": all, "toons": toons } }
            }));
            crate::token::proof(Some(secret), &token, "TEST", 0).unwrap()
        };
        r.s.clients.get_mut("a1").unwrap().facts = signed("creator", false, &["source", "destination"]);
        r.s.clients.get_mut("a2").unwrap().facts = signed("member", false, &["source"]);
        r.s.clients.get_mut("a3").unwrap().facts = signed("creator", false, &["destination"]);
        r.add("admin", Role::Audience, None);
        r.s.clients.get_mut("admin").unwrap().facts = signed("admin", true, &[]);
        let groups = r.s.presence().groups;
        r.add("picker", Role::Audience, None);
        let picker = r.s.clients.get_mut("picker").unwrap();
        picker.device = Some(protocol::DRAFT_DISCOVERY_DEVICE.into());
        picker.facts = signed("creator", false, &["source", "destination"]);
        assert_eq!(r.s.presence().groups, groups, "the picker is not a second live participant");
        let draft = DeckDraft {
            deck: "right".into(), chapter: "chapter:source:1".into(),
            canvases: vec![DeckDraftCanvas { scene: "private-scene".into(), representation: "private-canvas".into() }],
        };
        let ask = |r: &mut Room, id: &str, chapter: &str, now| {
            r.send(id, Message::DeckDraftQuery(DeckDraftQuery { chapter: chapter.into() }), now);
            let replies = r.inbox(id);
            let [reply] = replies.as_slice() else { panic!("expected one private reply: {replies:?}"); };
            assert_eq!(reply.from, "relay");
            let Message::DeckDraftSources(DeckDraftSources { chapter: echoed, drafts }) = &reply.message else { panic!("{reply:?}"); };
            assert_eq!(echoed, chapter);
            drafts.clone()
        };

        r.send("host", Message::DeckDraft(draft.clone()), 1_000);
        assert!(r.inbox("cond").is_empty(), "the conductor hears no advertisement");
        assert!(r.inbox("a1").is_empty(), "the advertisement is never broadcast, even to a member with grants");
        assert!(r.s.log.is_empty());
        assert!(!serde_json::to_string(&r.s.snapshot_of("cond")).unwrap().contains("private-canvas"));

        let destination = "chapter:destination:2";
        assert_eq!(ask(&mut r, "a1", destination, 2_000), std::slice::from_ref(&draft));
        assert_eq!(ask(&mut r, "picker", destination, 2_000), std::slice::from_ref(&draft));
        assert_eq!(ask(&mut r, "admin", destination, 2_000), std::slice::from_ref(&draft));
        assert!(ask(&mut r, "a2", destination, 2_000).is_empty(), "source grant alone");
        assert!(ask(&mut r, "a3", destination, 2_000).is_empty(), "destination grant alone");
        assert!(ask(&mut r, "cond", destination, 2_000).is_empty(), "a conductor without a proof");
        assert!(ask(&mut r, "admin", "chapter::2", 3_000).is_empty(), "missing destination toon");
        assert_eq!(ask(&mut r, "a2", "chapter:source:2", 3_000), std::slice::from_ref(&draft), "same-toon discovery with ownership");
        assert!(ask(&mut r, "admin", destination, 20_000).is_empty(), "expired proof on an open connection");
        assert!(r.s.log.is_empty(), "private replies cannot be replayed");

        r.send("host", Message::DeckDraft(DeckDraft { canvases: vec![], ..draft.clone() }), 4_000);
        assert!(ask(&mut r, "a1", destination, 4_000).is_empty(), "a withdrawn list disappears");
        r.send("host", Message::DeckDraft(draft), 5_000);
        r.s.leave("host", 6_000);
        r.drain();
        assert!(ask(&mut r, "a1", destination, 6_000).is_empty(), "a departed deck disappears");
    }

    /// a deck is told whether a conductor is in – when it joins, when the conductor leaves and comes back; the phones are not
    #[test]
    fn decks_hear_whether_a_conductor_is_in() {
        let told = |r: &mut Room, id: &str| r.inbox(id).into_iter().filter_map(|e| if let Message::Roles(x) = e.message { Some(x.conductor) } else { None }).collect::<Vec<_>>();
        let mut r = room();
        r.s.tell_roles();
        assert_eq!(told(&mut r, "outL"), [Some(true)]);
        assert_eq!(told(&mut r, "outR"), [Some(true)]);
        assert_eq!(told(&mut r, "a1"), Vec::<Option<bool>>::new(), "a phone hears nothing of it");
        assert_eq!(told(&mut r, "cond"), Vec::<Option<bool>>::new());
        r.s.tell_roles();
        assert_eq!(told(&mut r, "outL"), Vec::<Option<bool>>::new(), "only a change is told");
        r.s.leave("cond", 5);
        assert_eq!(told(&mut r, "outR"), [Some(false)], "the conductor is gone");
        r.add("cond2", Role::Conductor, None);
        r.s.tell_roles();
        assert_eq!(told(&mut r, "outR"), [Some(true)], "a conductor is back");
    }

    /// the cameras each client was last told, by client id
    fn cams(r: &mut Room, id: &str) -> Vec<Vec<protocol::LiveCamera>> {
        r.inbox(id).into_iter().filter_map(|e| if let Message::Cameras(c) = e.message { Some(c.cameras) } else { None }).collect()
    }

    fn holder_of(r: &Room, id: &str) -> Option<String> {
        r.s.cameras.holder(id).map(str::to_owned)
    }

    /// one holder per camera – the newest claim wins and the holder before hears it; the filter refuses; a dropped
    /// holder keeps the camera (away) and takes it again by its key, unless someone claimed it meanwhile; its pose reaches
    /// the conductor and the decks only while it holds a camera; the conductor forces and flashes.
    #[test]
    fn a_camera_has_one_holder_who_comes_back_by_its_key() {
        let mut r = room();
        r.add("maya", Role::Reader, None);
        r.add("ben", Role::Reader, None);
        r.drain();
        let crew = protocol::Admits { account: Some(vec![protocol::Account::Member]), approved: None, device: None, group: None };
        let cam = |id: &str, f: Option<protocol::Admits>| protocol::LiveCamera { id: id.into(), label: None, r#for: f, release_ms: None, holder: None, nick: None, away: None };
        let list = Message::Cameras(protocol::Cameras { cameras: vec![cam("scene:duet", None), cam("scene:duet > shot:crew", Some(crew))] });
        r.send("a1", list.clone(), 1);
        assert!(r.inbox("a1").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "only the conductor sets the cameras");
        r.send("cond", list, 2);
        let told = cams(&mut r, "maya");
        assert_eq!(told.len(), 1);
        assert_eq!(told[0].iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["scene:duet"], "a guest sees what it may take, no filter");
        assert!(cams(&mut r, "cond")[0][1].r#for.is_some(), "the conductor sees each filter");
        assert_eq!(cams(&mut r, "outL")[0].len(), 2, "a deck sees every camera");
        assert!(cams(&mut r, "a1").is_empty(), "an audience phone hears nothing of them");

        let claim = |c: &str, key: &str, resume: bool| Message::CameraClaim(protocol::CameraClaim { camera: c.into(), key: key.into(), resume: resume.then_some(true) });
        r.send("maya", claim("scene:duet > shot:crew", "km", false), 3);
        assert!(r.inbox("maya").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "camera")), "the filter refuses a guest");
        r.send("maya", claim("scene:duet", "km", false), 4);
        assert_eq!(holder_of(&r, "scene:duet").as_deref(), Some("maya"));
        assert_eq!(cams(&mut r, "ben").last().unwrap()[0].holder.as_deref(), Some("maya"), "a newcomer knows a claim would take over");
        r.send("ben", claim("scene:duet", "kb", false), 5);
        assert_eq!(cams(&mut r, "maya").last().unwrap()[0].holder.as_deref(), Some("ben"), "taken over: the holder before hears it");

        // the pose: only the holder's, to the conductor and the decks
        let pose = |t: f64| Message::HandPose(protocol::HandPose { t, p: vec![0.0, 1.5, 0.0], q: vec![0.0, 0.0, 0.0, 1.0] });
        r.drain();
        r.send("maya", pose(1.0), 6);
        r.send("ben", pose(1.0), 6);
        for (i, t) in [2.0, 3.0, 4.0, 5.0, 6.0, 7.0].into_iter().enumerate() {
            r.send("ben", pose(t), 7 + i as i64);
        }
        let got = r.inbox("cond");
        assert!(got.iter().all(|e| e.from == "ben"), "the one before streams into nothing");
        assert!(!got.is_empty() && got.iter().all(|e| matches!(e.message, Message::HandPose(_))));
        assert!(r.kinds("outL").contains(&"hand.pose"), "the decks take the pose");
        assert!(r.inbox("ben").iter().all(|e| !matches!(&e.message, Message::Error(x) if x.code == "rate")), "a pose stream is not the 5 / s bucket");
        assert!(r.kinds("a1").is_empty() && r.kinds("maya").is_empty());

        // Take it back; then maya drops: the camera stays hers, away, and her reload takes it again by its key
        r.send("maya", claim("scene:duet", "km", false), 20);
        r.drain();
        r.s.leave("maya", 21);
        let seen = cams(&mut r, "ben");
        assert_eq!((seen[0][0].holder.as_deref(), seen[0][0].away), (Some("maya"), Some(true)), "held, away");
        r.add("maya2", Role::Reader, None);
        r.send("maya2", claim("scene:duet", "km", true), 22);
        assert_eq!(holder_of(&r, "scene:duet").as_deref(), Some("maya2"), "back by itself, no question");
        // she drops again; ben claims meanwhile; her return is refused and she hears who holds it
        r.s.leave("maya2", 23);
        r.send("ben", claim("scene:duet", "kb", false), 24);
        r.add("maya3", Role::Reader, None);
        r.drain();
        r.send("maya3", claim("scene:duet", "km", true), 25);
        assert_eq!(holder_of(&r, "scene:duet").as_deref(), Some("ben"));
        assert_eq!(cams(&mut r, "maya3").last().unwrap()[0].holder.as_deref(), Some("ben"), "told again: taken over");

        // the conductor flashes (kept for the next holder) and forces ben onto the crew camera
        let flash = Message::CameraFlash(protocol::CameraFlash { camera: "scene:duet > shot:crew".into(), settings: serde_json::from_str(r#"{"label":"Crew"}"#).unwrap() });
        r.send("cond", flash, 26);
        r.send("cond", Message::CameraForce(protocol::CameraForce { client: "ben".into(), camera: "scene:duet > shot:crew".into(), r#where: None }), 27);
        assert_eq!((holder_of(&r, "scene:duet"), holder_of(&r, "scene:duet > shot:crew").as_deref()), (None, Some("ben")));
        assert!(r.kinds("ben").contains(&"camera.flash"), "the forced phone hears what it now is");
        // a show row's camera word names no phone: the relay picks the one holding another camera that passes the filter
        let phone = Some(protocol::Filter { device: Some("phone".into()), ..Default::default() });
        r.send("cond", Message::CameraForce(protocol::CameraForce { client: String::new(), camera: "scene:duet".into(), r#where: phone }), 27);
        assert!(r.inbox("cond").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "camera")), "nobody says it is a phone");
        r.send("cond", Message::CameraForce(protocol::CameraForce { client: String::new(), camera: "scene:duet".into(), r#where: None }), 27);
        assert_eq!((holder_of(&r, "scene:duet").as_deref(), holder_of(&r, "scene:duet > shot:crew")), (Some("ben"), None), "the row's word moved ben");
        r.send("cond", Message::CameraForce(protocol::CameraForce { client: "ben".into(), camera: "scene:duet > shot:crew".into(), r#where: None }), 27);
        r.send("ben", Message::CameraLeave(protocol::CameraLeave { camera: "scene:duet > shot:crew".into() }), 28);
        assert_eq!(holder_of(&r, "scene:duet > shot:crew"), None, "Leave");
        r.send("outL", claim("scene:duet", "ko", false), 29);
        assert!(r.inbox("outL").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "only a reader takes a camera");
    }

    /// #469: a handheld talks to the editor (the conductor) only; its newest pose wins, a late or malformed one never passes
    #[test]
    fn a_handheld_talks_to_the_conductor_and_hears_its_view() {
        let mut r = room();
        r.add("hand", Role::Handheld, None);
        r.drain();
        let pose = |t: f64, p: Vec<f64>| Message::HandPose(protocol::HandPose { t, p, q: vec![0.0, 0.0, 0.0, 1.0] });
        r.send("hand", pose(10.0, vec![0.0, 1.5, 0.0]), 1);
        r.send("hand", pose(5.0, vec![9.0, 9.0, 9.0]), 2); // late
        r.send("hand", pose(20.0, vec![0.0, 1.5]), 3); // malformed
        r.send("hand", Message::HandRecord(protocol::HandRecord { on: true }), 4);
        let got = r.inbox("cond");
        assert_eq!(got.iter().map(|e| e.message.kind()).collect::<Vec<_>>(), ["hand.pose", "hand.record"]);
        assert!(matches!(&got[0].message, Message::HandPose(p) if p.t == 10.0) && got[0].from == "hand");
        assert!(r.kinds("a1").is_empty() && r.kinds("outL").is_empty(), "nobody else hears the phone");
        assert!(r.inbox("hand").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "pose")));
        assert!(r.s.log.iter().all(|l| !matches!(serde_json::from_str::<Envelope>(l.frame.text.as_str()).unwrap().message, Message::HandPose(_))), "poses are never logged");
        r.send("hand", Message::Say(Default::default()), 5);
        assert!(r.inbox("hand").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "a handheld says nothing else");
        r.send("a1", pose(30.0, vec![0.0, 1.5, 0.0]), 6);
        assert!(r.inbox("a1").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "only a handheld sends a pose");
        let view = Message::HandView(protocol::HandView { shot: Some("sb-1".into()), on: true, recording: false, seconds: 0.0 });
        r.send("hand", view.clone(), 7);
        assert!(r.kinds("cond").is_empty(), "a handheld sends no view");
        assert_eq!(r.kinds("hand"), ["error"]);
        r.send("cond", view, 8);
        assert_eq!(r.kinds("hand"), ["hand.view"]);
        assert!(r.kinds("a1").is_empty());
    }

    /// #1214: a phone's motion reaches every deck and the conductor, the newest waiting one wins, a late one is dropped,
    /// a state other than live arrives in order, and only a handheld (it joined with a token) sends it
    #[test]
    fn a_phone_s_motion_reaches_the_decks_and_only_a_handheld_sends_it() {
        let mut r = room();
        r.add("hand", Role::Handheld, None);
        r.add("maya", Role::Reader, None);
        r.add("perf", Role::Performer, None);
        r.drain();
        let live = |t: f64, x: f64| Message::HandMotion(protocol::HandMotion { t, status: protocol::MotionStatus::Live, v: vec![x, 9.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0] });
        let motion = |e: &Envelope| match &e.message {
            Message::HandMotion(m) => Some((m.t, m.status, m.v.first().copied())),
            _ => None,
        };
        r.send("hand", live(10.0, 0.5), 1);
        r.send("hand", live(11.0, 0.7), 2);
        for deck in ["outL", "outR", "perf", "cond"] {
            let got = r.inbox(deck);
            assert_eq!(got.iter().filter_map(motion).collect::<Vec<_>>(), [(11.0, protocol::MotionStatus::Live, Some(0.7))], "{deck}: the newest waiting sample");
            assert_eq!(got[0].from, "hand");
        }
        assert!(r.kinds("a1").is_empty() && r.kinds("maya").is_empty() && r.kinds("bridge").is_empty(), "nobody else hears the phone");

        r.send("hand", live(9.0, 9.0), 3); // late
        r.send("hand", live(11.0, 9.0), 4); // not newer
        assert!(r.kinds("outL").is_empty(), "a stale sample is dropped");
        r.send("hand", Message::HandMotion(protocol::HandMotion { t: 12.0, status: protocol::MotionStatus::Live, v: vec![0.0; 3] }), 5);
        r.send("hand", Message::HandMotion(protocol::HandMotion { t: 13.0, status: protocol::MotionStatus::Denied, v: vec![0.0; 10] }), 5);
        r.send("hand", live(f64::NAN, 0.0), 5);
        assert_eq!(r.inbox("hand").iter().filter(|e| matches!(&e.message, Message::Error(x) if x.code == "motion")).count(), 3, "malformed: refused");
        assert!(r.kinds("outL").is_empty());

        // denied is a word that must arrive: in order behind the sample before it, not merged away
        r.send("hand", live(14.0, 0.1), 6);
        r.send("hand", Message::HandMotion(protocol::HandMotion { t: 15.0, status: protocol::MotionStatus::Denied, v: vec![] }), 7);
        let got: Vec<_> = r.inbox("outL").iter().filter_map(motion).collect();
        assert_eq!(got, [(14.0, protocol::MotionStatus::Live, Some(0.1)), (15.0, protocol::MotionStatus::Denied, None)]);
        assert!(r.s.log.iter().all(|l| !l.frame.text.as_str().contains("hand.motion")), "motion is never logged");

        // a role without the handheld's token is refused
        for who in ["maya", "a1", "outL", "cond"] {
            r.drain();
            r.send(who, live(100.0, 0.0), 8);
            assert!(r.inbox(who).iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "{who} is refused");
            assert!(r.kinds("outR").is_empty() && r.kinds("perf").is_empty(), "{who}'s motion reaches no deck");
        }

        // over 60 / s: dropped, counted
        r.drain();
        let before = r.s.dropped;
        for i in 0..40 {
            r.send("hand", live(200.0 + f64::from(i), 0.0), 1000);
        }
        assert_eq!(r.s.dropped - before, 25, "a burst of 15, then the rate");
    }

    #[test]
    fn a_camera_holding_reader_s_motion_reaches_the_decks() {
        let mut r = room();
        r.add("maya", Role::Reader, None);
        r.add("ben", Role::Reader, None);
        r.drain();
        let live = |t: f64, x: f64| Message::HandMotion(protocol::HandMotion { t, status: protocol::MotionStatus::Live, v: vec![x, 9.8, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0] });
        // a reader that holds nothing is refused, as U11 says
        r.send("maya", live(5.0, 0.9), 1);
        assert!(r.inbox("maya").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "no camera: no motion");
        assert!(r.kinds("outL").is_empty());

        let cam = protocol::LiveCamera { id: "scene:duet".into(), label: None, r#for: None, release_ms: None, holder: None, nick: None, away: None };
        r.send("cond", Message::Cameras(protocol::Cameras { cameras: vec![cam] }), 2);
        r.send("maya", Message::CameraClaim(protocol::CameraClaim { camera: "scene:duet".into(), key: "km".into(), resume: None }), 3);
        r.drain();
        r.send("maya", live(10.0, 0.5), 4);
        r.send("maya", live(11.0, 0.7), 5);
        for who in ["outL", "outR", "cond"] {
            let heard: Vec<(f64, f64)> = r
                .inbox(who)
                .iter()
                .filter_map(|e| match &e.message {
                    Message::HandMotion(m) => Some((m.t, m.v[0])),
                    _ => None,
                })
                .collect();
            assert_eq!(heard, [(11.0, 0.7)], "{who}: the newest waiting sample");
        }
        // a state has no channels and still arrives
        r.send("maya", Message::HandMotion(protocol::HandMotion { t: 12.0, status: protocol::MotionStatus::Denied, v: vec![] }), 6);
        assert!(r.inbox("outL").iter().any(|e| matches!(&e.message, Message::HandMotion(m) if m.status == protocol::MotionStatus::Denied && m.v.is_empty())));

        // another reader, holding nothing, is refused
        r.drain();
        r.send("ben", live(13.0, 0.0), 7);
        assert!(r.inbox("ben").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "ben holds no camera");
        assert!(r.kinds("outR").is_empty(), "ben's motion reaches no deck");
    }

    #[test]
    fn the_conductor_kicks_and_renames_a_client() {
        let mut r = room();
        r.send("cond", Message::Rename(protocol::Rename { client: "a1".into(), nick: "mouse".into() }), 1);
        assert_eq!(r.s.clients["a1"].nick.as_deref(), Some("mouse"));
        assert!(r.kinds("a1").contains(&"rename"));
        r.send("cond", Message::Kick(protocol::Kick { client: "a2".into() }), 1);
        assert!(r.inbox("a2").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "kicked")));
        r.send("a1", Message::Kick(protocol::Kick { client: "a2".into() }), 1);
        assert!(r.inbox("a1").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "a phone does not kick");
    }

    #[test]
    fn a_reader_sends_its_story_to_the_conductor_and_is_limited_like_the_audience() {
        let mut r = room();
        r.add("phone", Role::Reader, None);
        r.send("phone", drive(), 0);
        r.drain();
        let story = || Message::Story(loose(r#"{ "type": "showMessage", "id": "ch3.start" }"#));
        r.send("phone", story(), 1);
        assert_eq!(r.kinds("cond"), ["story"]);
        assert!(r.kinds("outL").is_empty(), "the outlets do not hear a reader");
        for _ in 0..AUDIENCE_RATE as i32 {
            r.send("phone", story(), 2);
        }
        assert!(r.inbox("phone").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "rate")));
    }

    /// #517: a reader's joinScene reaches the deck that asked (`deck.story`) besides the conductor – not a deck that did not
    /// ask, not the outlets; an ask lapses after `LAPSE_MS` and goes with its deck; only a deck asks
    #[test]
    fn a_reader_s_story_reaches_the_decks_that_asked() {
        let mut r = room();
        r.add("phone", Role::Reader, None);
        r.add("asks", Role::Musician, Some(DECKS));
        r.add("quiet", Role::Musician, Some(DECKS));
        r.send("phone", drive(), 0);
        r.drain();
        r.send("asks", Message::DeckStory(protocol::Empty {}), 0);
        assert!(r.kinds("quiet").is_empty() && r.kinds("cond").is_empty(), "an ask goes nowhere");
        let join = || Message::Story(loose(r#"{ "type": "joinScene", "params": { "characters": [{ "character": "catpope" }] }, "id": "e1" }"#));
        r.send("phone", join(), 1000);
        let got = r.inbox("asks");
        assert_eq!(got.len(), 1);
        assert!(matches!(&got[0].message, Message::Story(p) if p["type"] == "joinScene" && p["params"]["characters"][0]["character"] == "catpope"));
        assert_eq!(got[0].from, "phone");
        assert_eq!(r.kinds("cond"), ["story"], "the conductor still hears it");
        assert!(r.kinds("quiet").is_empty(), "a deck that did not ask gets nothing");
        assert!(r.kinds("outL").is_empty() && r.kinds("a1").is_empty());
        // the ask lapses unless asked again
        let lapse = protocol::LAPSE_MS as i64;
        r.send("phone", join(), lapse - 1);
        assert_eq!(r.kinds("asks"), ["story"]);
        r.send("phone", join(), lapse + 1);
        assert!(r.kinds("asks").is_empty(), "lapsed");
        r.send("asks", Message::DeckStory(protocol::Empty {}), lapse + 2);
        r.send("phone", join(), lapse + 1000);
        assert_eq!(r.kinds("asks"), ["story"], "asked again");
        // only a deck asks; a deck that left takes its ask along
        r.send("a1", Message::DeckStory(protocol::Empty {}), lapse + 2000);
        assert!(r.inbox("a1").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")));
        r.s.leave("asks", lapse + 3000);
        r.drain();
        r.add("asks", Role::Musician, Some(DECKS));
        r.send("phone", join(), lapse + 4000);
        assert!(r.kinds("asks").is_empty(), "a new link asks anew");
    }

    fn drive() -> Message {
        Message::ReaderDrive(protocol::ReaderDrive::default())
    }

    /// the drivers the reader `id` heard (`reader.drive`), in order – None: nobody drives
    fn drivers(r: &mut Room, id: &str) -> Vec<Option<String>> {
        r.inbox(id).into_iter().filter_map(|e| if let Message::ReaderDrive(d) = e.message { Some(d.driver) } else { None }).collect()
    }

    /// #527: one reader drives at a time. A reader joins without driving – its story reaches nobody; the newest claim
    /// drives, the reader before hears it was taken over and its later story reaches nobody; the driver leaves → nobody
    /// drives, in presence and to the readers
    #[test]
    fn the_newest_reader_drives_and_the_one_before_reaches_nobody() {
        let mut r = room();
        r.add("first", Role::Reader, None);
        r.add("second", Role::Reader, None);
        r.add("asks", Role::Musician, Some(DECKS));
        r.s.clients.get_mut("second").unwrap().nick = Some("Mira".into());
        r.send("asks", Message::DeckStory(protocol::Empty {}), 0);
        r.drain();
        let join = || Message::Story(loose(r#"{ "type": "joinScene", "params": { "characters": [{ "character": "catpope" }] }, "id": "e1" }"#));
        // unclaimed: nobody hears it, and it is no error
        r.send("first", join(), 10);
        assert!(r.kinds("cond").is_empty() && r.kinds("asks").is_empty(), "an unclaimed reader's story reaches nobody");
        assert!(r.kinds("first").is_empty());
        assert_eq!(r.s.presence().driver, None);
        assert_eq!(r.s.snapshot_for(Role::Reader, None).driver, None);
        // the first claims: every reader hears who drives, its story goes on
        r.send("first", drive(), 1000);
        assert_eq!(drivers(&mut r, "first"), [Some("first".to_string())]);
        assert_eq!(drivers(&mut r, "second"), [Some("first".to_string())], "a newcomer knows a claim would take over");
        assert_eq!(r.s.snapshot_for(Role::Reader, None).driver.as_deref(), Some("first"), "so does a reader that joins later");
        assert_eq!(r.kinds("cond"), ["presence"], "the conductor sees it in presence");
        r.send("first", join(), 1100);
        assert_eq!(r.kinds("cond"), ["story"]);
        assert_eq!(r.kinds("asks"), ["story"]);
        // the second claims: the first hears it was taken over; its later story reaches nobody, the second's goes on
        r.send("second", drive(), 2000);
        assert_eq!(drivers(&mut r, "first"), [Some("second".to_string())], "taken over");
        assert_eq!(drivers(&mut r, "second"), [Some("second".to_string())]);
        let p = r.s.presence();
        assert_eq!(p.driver.as_deref(), Some("second"));
        let readers = p.readers.unwrap();
        assert_eq!((readers.len(), readers["second"].nick.as_deref()), (2, Some("Mira")), "the linked readers by name");
        r.drain();
        r.send("first", join(), 2100);
        assert!(r.kinds("cond").is_empty() && r.kinds("asks").is_empty(), "the one before reaches nobody");
        r.send("second", join(), 2200);
        assert_eq!((r.kinds("cond"), r.kinds("asks")), (vec!["story"], vec!["story"]));
        assert!(r.kinds("outL").is_empty() && r.kinds("a1").is_empty(), "nobody else hears who drives");
        // the one before does not take the place back by its story; the driver leaves → nobody drives
        r.s.leave("second", 3000);
        assert_eq!(drivers(&mut r, "first"), [None]);
        assert_eq!(r.s.presence().driver, None, "presence shows no driver");
        assert!(r.inbox("cond").iter().any(|e| matches!(&e.message, Message::Presence(p) if p.driver.is_none() && p.readers.as_ref().is_some_and(|x| x.len() == 1))));
        r.send("first", join(), 3100);
        assert!(r.kinds("cond").is_empty(), "nobody drives: nobody hears");
        // a non-driver leaving changes nothing; only a reader claims
        r.send("first", drive(), 4000);
        r.add("third", Role::Reader, None);
        r.drain();
        r.s.leave("third", 4100);
        assert!(drivers(&mut r, "first").is_empty());
        assert_eq!(r.s.presence().driver.as_deref(), Some("first"));
        r.send("a1", drive(), 4200);
        assert!(r.inbox("a1").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")));
        assert_eq!(r.s.presence().driver.as_deref(), Some("first"));
    }

    #[test]
    fn a_seat_goes_offline_when_its_link_is_gone_and_only_what_comes_up_passes() {
        let mut r = room();
        r.add("foy", Role::Seat, Some("foyer"));
        r.drain();
        let state = SeatState { row: Some("idle".into()), ..Default::default() };
        r.send("foy", Message::SeatState(state), 1);
        assert_eq!(r.s.presence().seats.unwrap()["foyer"].online, Some(true));
        r.send("foy", Message::Panic(Panic { black: Some(true), stop: None }), 2);
        assert!(r.inbox("foy").iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "a seat cannot give orders upward");
        r.s.leave("foy", 3);
        assert_eq!(r.s.presence().seats.unwrap()["foyer"].online, Some(false));
    }

    fn cell(json: &str) -> Cell {
        serde_json::from_str(json).unwrap()
    }

    fn loose(json: &str) -> Loose {
        serde_json::from_str(json).unwrap()
    }

    fn vote(rule: VoteRule, groups: Option<Vec<&str>>) -> VoteOpen {
        VoteOpen {
            vote: "v1".into(),
            options: vec!["stay".into(), "go".into()],
            rule,
            n: Some(2),
            seconds: 10,
            fallback: None,
            groups: groups.map(|g| g.into_iter().map(str::to_owned).collect()),
            r#where: None,
            show: None,
            question: None,
            labels: None,
            story: None,
        }
    }

    fn tempo(bpm: f64, at: Option<i64>) -> Message {
        Message::Tempo(Tempo { bpm, per_bar: 4, beat: 8.0, running: true, at, domain: None })
    }

    /// #321: the show clock's anchor – the lead when it comes without a moment, everyone else gets it, the snapshot keeps
    /// it (a deck joining later follows at once); a bridge and the audience never send it
    #[test]
    fn the_show_clocks_anchor_is_scheduled_kept_and_routed() {
        let mut r = room();
        r.add("d1", Role::Musician, Some(DECKS));
        r.add("d2", Role::Musician, Some(DECKS));
        r.drain();
        r.send("d1", tempo(128.0, None), 1_000);
        let got = r.inbox("d2");
        let Message::Tempo(t) = &got[0].message else { panic!("{got:?}") };
        assert_eq!((got[0].at, t.at, got[0].from.as_str()), (Some(1_050), Some(1_050), "d1"), "now + the lead, in the anchor too");
        assert_eq!(r.kinds("cond"), ["tempo"]);
        assert_eq!(r.kinds("a1"), ["tempo"], "phones follow the show too");
        assert!(r.inbox("d1").is_empty(), "not back to the leader");
        // a leader's own moment stays
        r.send("d1", tempo(130.0, Some(5_000)), 1_100);
        assert_eq!(r.inbox("d2")[0].at, Some(1_150));
        assert_eq!(r.s.snapshot_for(Role::Musician, Some(DECKS)).tempo.unwrap().at, Some(5_000));
        assert_eq!(r.s.snapshot_for(Role::Audience, Some("left")).tempo.unwrap().bpm, 130.0);
        assert!(r.s.snapshot_for(Role::Bridge, None).tempo.is_none());
        r.drain();
        for who in ["a1", "bridge"] {
            r.send(who, tempo(90.0, None), 1_200);
            assert_eq!(r.inbox(who)[0].message.kind(), "error", "{who}");
        }
        assert_eq!(r.s.snapshot_for(Role::Conductor, None).tempo.unwrap().bpm, 130.0);
    }

    /// #321: one leader – a second deck is refused while the first is connected, takes over once it left; the conductor
    /// may always lead
    #[test]
    fn the_show_clock_has_one_leader() {
        let mut r = room();
        r.add("d1", Role::Musician, Some(DECKS));
        r.add("d2", Role::Musician, Some(DECKS));
        r.drain();
        r.send("d1", tempo(120.0, None), 0);
        r.drain();
        r.send("d2", tempo(140.0, None), 10);
        let err = r.inbox("d2");
        let Message::Error(e) = &err[0].message else { panic!("{err:?}") };
        assert_eq!((e.code.as_str(), e.message.as_str()), ("tempo", "d1 leads the show clock"));
        assert!(r.inbox("d1").is_empty());
        r.send("cond", tempo(100.0, None), 20);
        assert_eq!(r.kinds("d1"), ["tempo"], "the conductor takes the lead");
        r.send("d1", tempo(120.0, None), 30);
        assert_eq!(r.kinds("d1"), ["error"], "now the conductor leads");
        r.s.leave("cond", 40);
        r.drain();
        r.send("d2", tempo(140.0, None), 50);
        assert_eq!(r.kinds("d1"), ["tempo"], "the leader left: another deck may lead");
        assert_eq!(r.s.snapshot_for(Role::Musician, Some(DECKS)).tempo.unwrap().bpm, 140.0);
    }

    #[test]
    fn only_the_conductor_changes_state() {
        let mut r = room();
        r.send("a1", Message::Panic(Panic { black: Some(true), stop: None }), 0);
        let e = r.inbox("a1");
        assert!(matches!(&e[0].message, Message::Error(x) if x.code == "authority"), "{e:?}");
        assert!(r.inbox("outL").is_empty());
        // relay kinds come from nobody but the uplink
        r.send("outL", Message::Snapshot(Snapshot::default()), 0);
        assert_eq!(r.kinds("outL"), ["error"]);
        // device input only from the bridge
        r.send("cond", Message::Devices(protocol::Devices { ports: vec![] }), 0);
        assert_eq!(r.kinds("cond"), ["error"]);
    }

    #[test]
    fn audience_is_rate_limited() {
        let mut r = room();
        for _ in 0..5 {
            r.send("a1", Message::React(protocol::React { kind: "applause".into() }), 1_000);
        }
        assert_eq!(r.kinds("cond"), ["react"; 5], "reacts go to the conductor");
        r.send("a1", Message::React(protocol::React { kind: "applause".into() }), 1_000);
        assert_eq!(r.kinds("a1"), ["error"]);
        // 200 ms later one token is back
        r.send("a1", Message::React(protocol::React { kind: "applause".into() }), 1_200);
        assert_eq!(r.kinds("cond"), ["react"]);
        // the conductor is never limited
        for _ in 0..20 {
            r.send("cond", Message::Ping(protocol::Ping { t0: 1 }), 1_200);
        }
        assert_eq!(r.inbox("cond").len(), 20);
    }

    #[test]
    fn timed_kinds_get_the_lead() {
        let mut r = room();
        r.send("cond", Message::Cell(CellChange { outlet: "left".into(), cell: cell(r#"{"mode":"black"}"#) }), 1_000);
        let e = r.inbox("outL");
        assert_eq!(e[0].at, Some(1_050));
        assert!(r.inbox("outR").is_empty(), "a cell goes to its outlet only");
        r.drain();
        // an explicit `at` stays
        let mut env = Envelope::new("", Message::Say(loose(r#"{"outlet":"right","text":"stand up"}"#)));
        env.at = Some(5_000);
        r.s.handle("cond", env, 1_000, 50);
        let e = r.inbox("a3");
        assert_eq!(e[0].at, Some(5_000));
        assert!(r.inbox("a1").is_empty());
    }

    #[test]
    fn cue_splits_per_outlet() {
        let mut r = room();
        let actions = vec![
            loose(r#"{"say":{"outlet":"left","text":{"de":"Aufstehen"}}}"#),
            loose(r#"{"stage":{"outlet":"right","layer":"l1","show":true}}"#),
            loose(r#"{"say":{"outlet":"left","text":{"de":"Klatschen"}}}"#),
        ];
        r.send("cond", Message::Cue(Cue { id: "c1".into(), actions }), 0);
        let left = r.inbox("a1");
        let Message::Cue(c) = &left[0].message else { panic!() };
        assert_eq!(c.actions.len(), 2, "both left actions in one message");
        assert_eq!(r.inbox("outR").len(), 1);
        assert_eq!(r.inbox("a3").len(), 1, "the right audience is group right too");
        // the last say per group is in the snapshot
        let s = r.s.snapshot_for(Role::Audience, Some("left"));
        assert_eq!(s.say.unwrap()["left"]["text"]["de"], "Klatschen");
    }

    #[test]
    fn snapshots_per_role() {
        let mut r = room();
        let mut vars = HashMap::new();
        vars.insert("mood".to_owned(), 2.0);
        r.send("cond", Message::State(State { row: 3, slice: 12, vars, inventory: Some(vec!["lp".into()]) }), 0);
        r.send("cond", Message::Cell(CellChange { outlet: "left".into(), cell: cell(r#"{"mode":"own"}"#) }), 0);
        r.send("cond", Message::Cell(CellChange { outlet: "right".into(), cell: cell(r#"{"mode":"black"}"#) }), 0);
        let c = r.s.snapshot_for(Role::Conductor, None);
        assert_eq!(c.cells.as_ref().unwrap().len(), 2);
        assert_eq!(c.state.as_ref().unwrap().vars["mood"], 2.0);
        let o = r.s.snapshot_for(Role::Output, Some("left"));
        assert_eq!(o.cells.unwrap().keys().collect::<Vec<_>>(), ["left"]);
        let a = r.s.snapshot_for(Role::Audience, Some("right"));
        assert!(a.state.as_ref().unwrap().vars.is_empty(), "no story variables on phones");
        assert_eq!(a.state.unwrap().slice, 12);
        // panic black turns every known cell black
        r.send("cond", Message::Panic(Panic { black: Some(true), stop: None }), 0);
        let o = r.s.snapshot_for(Role::Output, Some("left"));
        assert_eq!(o.cells.unwrap()["left"].mode, CellMode::Black);
    }

    /// The editor (the top conductor) panics: every deck of the session hears it at once and a deck that joins now is black;
    /// its resume (the core's cells again) brings the cells back, also for a deck that joins after.
    #[test]
    fn the_conductors_panic_reaches_every_deck_and_its_cells_bring_them_back() {
        let mut r = room();
        r.add("deck", Role::Musician, Some("decks"));
        r.send("cond", Message::Cell(CellChange { outlet: "left".into(), cell: cell(r#"{"mode":"own","layers":[{"id":"piece","src":{"kind":"piece","p":{"piece":"scene:nave"}}}]}"#) }), 0);
        r.drain();
        r.send("cond", Message::Panic(Panic { black: Some(true), stop: Some(true) }), 10);
        for id in ["outL", "outR", "deck", "bridge"] {
            let got = r.inbox(id);
            assert!(matches!(got.as_slice(), [e] if matches!(&e.message, Message::Panic(p) if p.black == Some(true) && p.stop == Some(true))), "{id}: {got:?}");
            assert_eq!(got[0].at, Some(10 + 50), "every deck on the same moment");
        }
        assert!(r.inbox("cond").is_empty(), "not back to the sender");
        assert_eq!(r.s.snapshot_for(Role::Output, Some("left")).cells.unwrap()["left"].mode, CellMode::Black);

        r.send("cond", Message::Cell(CellChange { outlet: "left".into(), cell: cell(r#"{"mode":"own","layers":[{"id":"piece","src":{"kind":"piece","p":{"piece":"scene:nave"}}}]}"#) }), 20);
        assert_eq!(r.kinds("outL"), ["cell"]);
        assert_eq!(r.s.snapshot_for(Role::Output, Some("left")).cells.unwrap()["left"].mode, CellMode::Own, "a deck joining now plays again");
    }

    /// #186: the outlet's preload stays for its snapshot (a deck that reconnects resolves its cell's media ids); the
    /// output's `media.ready` reaches the conductor, and the output counts as ready once nothing is missing
    #[test]
    fn media_preload_and_ready() {
        let mut r = room();
        let item = |id: &str| MediaItem { id: id.into(), url: Some(format!("https://cdn/{id}.webm")), set: None, spot: None, mode: None, bytes: None };
        let preload = protocol::MediaPreload { outlet: "left".into(), items: vec![item("choir"), item("organ")] };
        r.send("cond", Message::MediaPreload(preload.clone()), 0);
        assert_eq!(r.kinds("outL"), ["media.preload"]);
        assert!(r.kinds("outR").is_empty(), "another outlet's preload");
        assert_eq!(r.s.snapshot_for(Role::Output, Some("left")).media.unwrap()["left"], preload);
        assert!(r.s.snapshot_for(Role::Output, Some("right")).media.is_none());
        r.drain();

        let ready = |missing: &[&str]| MediaReady {
            outlet: "left".into(),
            ready: vec!["organ".into()],
            missing: missing.iter().map(|m| m.to_string()).collect(),
            why: None,
        };
        r.send("outL", Message::MediaReady(ready(&["choir"])), 0);
        let inbox = r.inbox("cond");
        assert!(inbox.iter().any(|e| matches!(&e.message, Message::MediaReady(m) if m.missing == ["choir"])));
        assert!(r.s.presence().ready.is_empty(), "something is missing");
        assert!(r.kinds("outR").is_empty(), "the answer goes to the conductor only");
        r.send("outL", Message::MediaReady(ready(&[])), 0);
        assert_eq!(r.s.presence().ready, ["outL"]);
        // an audience phone may not preload for others
        assert_eq!(r.send("a1", Message::MediaPreload(preload), 0), After::Nothing);
        assert!(r.kinds("a1").contains(&"error"));
    }

    #[test]
    fn vote_majority_closes_at_the_deadline() {
        let mut r = room();
        assert_eq!(r.send("cond", Message::VoteOpen(vote(VoteRule::Majority, None)), 1_000), After::VoteOpened);
        assert_eq!(r.kinds("a1"), ["vote.open"]);
        assert!(r.inbox("outL").is_empty(), "outputs do not vote");
        r.send("a1", Message::VoteCast(VoteCast { vote: "v1".into(), option: 1 }), 2_000);
        r.send("a2", Message::VoteCast(VoteCast { vote: "v1".into(), option: 1 }), 2_000);
        r.send("outL", Message::VoteCast(VoteCast { vote: "v1".into(), option: 0 }), 2_000);
        assert_eq!(r.kinds("outL"), ["error"], "an output is no voter");
        assert_eq!(r.kinds("cond"), ["vote.open"], "the conductor sees the vote open too");
        assert!(r.s.tick(2_250), "a3 has not voted yet");
        let t = r.inbox("cond");
        let Message::VoteTally(t) = &t[0].message else { panic!("{t:?}") };
        assert_eq!((t.counts.clone(), t.voters, t.left, t.expected), (vec![0, 2], 2, 8_750, Some(3)));
        assert!(t.groups.is_some() && t.paused.is_none());
        assert!(r.inbox("a1").is_empty(), "the tally is hidden from the audience by default");
        assert!(!r.s.tick(11_000));
        let res = r.inbox("outL");
        let Message::VoteResult(v) = &res[0].message else { panic!("{res:?}") };
        assert_eq!((v.option, v.how), (1, VoteHow::Rule));
        assert!(r.s.vote.is_none());
    }

    #[test]
    fn vote_closes_when_every_connected_voter_has_voted() {
        let mut r = room();
        r.send("cond", Message::VoteOpen(vote(VoteRule::Majority, None)), 0);
        r.drain();
        for id in ["a1", "a2"] {
            r.send(id, Message::VoteCast(VoteCast { vote: "v1".into(), option: 0 }), 10);
        }
        assert!(r.s.vote.is_some(), "a3 is still to vote");
        r.send("a3", Message::VoteCast(VoteCast { vote: "v1".into(), option: 1 }), 20);
        assert!(r.s.vote.is_none(), "all three cast: closed before the timer");
        let res = r.inbox("cond");
        let Message::VoteResult(v) = &res[0].message else { panic!("{res:?}") };
        assert_eq!((v.option, v.how), (0, VoteHow::Rule));
    }

    #[test]
    fn hold_stops_the_clock_and_a_held_vote_waits_for_the_conductor() {
        let mut r = room();
        r.send("cond", Message::VoteOpen(vote(VoteRule::Majority, None)), 0);
        r.drain();
        r.send("cond", Message::VoteHold(VoteHold { vote: "v1".into(), hold: true }), 1_000);
        assert!(r.s.tick(60_000), "held: no deadline");
        let t = r.inbox("cond");
        let Message::VoteTally(t) = &t[0].message else { panic!("{t:?}") };
        assert_eq!((t.paused, t.left), (Some(true), 9_000));
        for id in ["a1", "a2", "a3"] {
            r.send(id, Message::VoteCast(VoteCast { vote: "v1".into(), option: 1 }), 61_000);
        }
        assert!(r.s.vote.is_some(), "everyone voted, but the conductor holds");
        r.send("cond", Message::VoteHold(VoteHold { vote: "v1".into(), hold: false }), 62_000);
        assert!(!r.s.tick(62_250), "run on: all voted → closed");
        assert_eq!(r.send("a1", Message::VoteHold(VoteHold { vote: "v1".into(), hold: true }), 63_000), After::Nothing);
    }

    #[test]
    fn a_voter_sees_the_tally_only_after_voting_and_only_when_the_vote_shows_it() {
        let mut r = room();
        let mut open = vote(VoteRule::Majority, None);
        open.show = Some(true);
        r.send("cond", Message::VoteOpen(open), 0);
        r.drain();
        r.send("a1", Message::VoteCast(VoteCast { vote: "v1".into(), option: 0 }), 10);
        assert!(r.s.tick(260));
        let t = r.inbox("a1");
        let Message::VoteTally(t) = &t[0].message else { panic!("{t:?}") };
        assert!(t.groups.is_none() && t.expected.is_none(), "a voter gets the totals only");
        assert!(r.inbox("a2").is_empty(), "a2 has not voted: no results");
    }

    #[test]
    fn vote_first_to_n_and_override() {
        let mut r = room();
        r.send("cond", Message::VoteOpen(vote(VoteRule::First, None)), 0);
        r.drain();
        r.send("a1", Message::VoteCast(VoteCast { vote: "v1".into(), option: 0 }), 10);
        assert!(r.s.vote.is_some());
        r.send("a3", Message::VoteCast(VoteCast { vote: "v1".into(), option: 0 }), 10);
        assert!(r.s.vote.is_none(), "closed when option 0 reached n = 2");
        assert_eq!(r.kinds("cond"), ["vote.result"]);
        r.drain();

        r.send("cond", Message::VoteOpen(vote(VoteRule::Majority, Some(vec!["right"]))), 20);
        assert_eq!(r.kinds("a3"), ["vote.open"]);
        assert!(r.inbox("a1").is_empty(), "only the right group votes");
        r.send("a1", Message::VoteCast(VoteCast { vote: "v1".into(), option: 1 }), 30);
        assert_eq!(r.kinds("a1"), ["error"]);
        r.send("cond", Message::VoteClose(VoteClose { vote: "v1".into(), r#override: Some(1) }), 40);
        let res = r.inbox("a1");
        let Message::VoteResult(v) = &res[0].message else { panic!() };
        assert_eq!((v.option, v.how), (1, VoteHow::Override));
    }

    /// #547: a vote with a filter, as the cell gives it
    fn vote_where(groups: Option<Vec<&str>>, filter: &str) -> VoteOpen {
        VoteOpen { r#where: Some(serde_json::from_str(filter).unwrap()), show: Some(true), ..vote(VoteRule::Majority, groups) }
    }

    fn cast_v1(r: &mut Room, id: &str, option: i64) {
        r.send(id, Message::VoteCast(VoteCast { vote: "v1".into(), option }), 10);
    }

    impl Room {
        /// a client with the device it says and the account facts its proof states (lib.rs `join` takes them so)
        fn add_as(&mut self, id: &str, role: Role, group: &str, device: &str, account: &[protocol::Account]) {
            let outbox = Outbox::new();
            let mut c = Client::new(role, Some(group.into()), None, outbox.clone(), 0);
            c.device = Some(device.into());
            c.facts.account = account.to_vec();
            self.s.join(id.into(), c);
            self.rx.insert(id.into(), outbox);
        }

        fn expected(&mut self, now: i64) -> Option<i64> {
            assert!(self.s.tick(now));
            self.inbox("cond").iter().find_map(|e| match &e.message {
                Message::VoteTally(t) => Some(t.expected),
                _ => None,
            })?
        }
    }

    /// #547: a member filter – only a proven member hears the vote, is counted and may cast; a guest (the room's phones,
    /// the outputs) never hears it, not on a replay nor in a snapshot, and its cast is refused; the conductor hears it all
    #[test]
    fn a_vote_with_a_filter_reaches_counts_and_takes_only_who_passes() {
        let mut r = room();
        r.add_as("m1", Role::Audience, "left", "phone", &[protocol::Account::Member]);
        r.add_as("m2", Role::Audience, "right", "phone", &[protocol::Account::Member]);
        r.drain();
        let open = vote_where(Some(vec!["left"]), r#"{ "account": ["member"] }"#);
        assert_eq!(r.send("cond", Message::VoteOpen(open), 0), After::VoteOpened);
        assert_eq!(r.kinds("m1"), ["vote.open"]);
        assert_eq!(r.kinds("cond"), ["vote.open"], "the conductor hears it");
        for id in ["a1", "a2", "a3", "outL", "outR", "m2", "bridge"] {
            assert!(r.inbox(id).is_empty(), "{id} does not pass (or sits in another group): it never hears the vote");
        }
        assert!(r.s.snapshot_of("m1").vote.is_some() && r.s.snapshot_of("cond").vote.is_some());
        assert!(r.s.snapshot_of("a1").vote.is_none() && r.s.snapshot_of("outL").vote.is_none(), "nor in a late snapshot");
        let replayed = |r: &Room, id: &str| r.s.missed(id, 0).iter().any(|t| t.contains("vote.open"));
        assert!(replayed(&r, "m1") && !replayed(&r, "a1"), "nor on a replay");
        assert_eq!(r.expected(250), Some(1), "M counts only who passed");
        cast_v1(&mut r, "a1", 0);
        cast_v1(&mut r, "m2", 0);
        assert_eq!((r.kinds("a1"), r.kinds("m2")), (vec!["error"], vec!["error"]), "a guest's cast and another group's are refused");
        assert!(r.s.vote.as_ref().unwrap().casts.is_empty());
        cast_v1(&mut r, "m1", 1);
        assert!(r.s.vote.is_none(), "every voter (one) has cast: closed");
        let res = r.inbox("a1");
        let Message::VoteResult(v) = &res[0].message else { panic!("{res:?}") };
        assert_eq!((v.option, v.counts.clone()), (1, vec![0, 1]), "the result goes to everyone, as before");
    }

    /// #547: decks vote when the filter lets them (today's "never an output" is the rule without a filter): every client
    /// that takes a role in the listed groups and passes – a native deck in it, not a browser deck nor a phone
    #[test]
    fn a_deck_that_passes_the_filter_votes_and_one_that_does_not_is_refused() {
        let mut r = room();
        r.add_as("nat", Role::Output, "left", "native", &[]);
        r.add_as("perf", Role::Performer, "right", "native", &[]);
        r.add_as("web", Role::Output, "left", "browser", &[]);
        r.add_as("tel", Role::Audience, "left", "phone", &[]);
        r.drain();
        r.send("cond", Message::VoteOpen(vote_where(Some(vec!["left", "right"]), r#"{ "device": "native" }"#)), 0);
        assert_eq!((r.kinds("nat"), r.kinds("perf")), (vec!["vote.open"], vec!["vote.open"]));
        assert!(r.inbox("web").is_empty() && r.inbox("tel").is_empty() && r.inbox("outL").is_empty());
        assert_eq!(r.expected(250), Some(2));
        cast_v1(&mut r, "web", 0);
        cast_v1(&mut r, "outL", 0);
        assert_eq!((r.kinds("web"), r.kinds("outL")), (vec!["error"], vec!["error"]));
        cast_v1(&mut r, "nat", 1);
        assert!(r.s.tick(500), "perf is still to vote");
        let t = r.inbox("nat");
        assert!(matches!(&t[..], [e] if matches!(&e.message, Message::VoteTally(t) if t.voters == 1)), "a voter that cast sees the tally: {t:?}");
        assert!(r.inbox("web").is_empty(), "no tally for one that does not pass");
        cast_v1(&mut r, "perf", 0);
        assert!(r.s.vote.is_none(), "both decks cast: closed");
    }

    /// #547: a client moved into a listed group mid-vote finds the vote in its new snapshot when it passes
    #[test]
    fn a_client_assigned_into_the_vote_finds_it_in_its_snapshot() {
        let mut r = room();
        r.add_as("m1", Role::Audience, "right", "phone", &[protocol::Account::Member]);
        r.send("cond", Message::VoteOpen(vote_where(Some(vec!["left"]), r#"{ "account": ["member"] }"#)), 0);
        r.drain();
        r.send("cond", Message::Assign(Assign { client: "m1".into(), group: "left".into(), lock: None }), 5);
        let got = r.inbox("m1");
        assert!(got.iter().any(|e| matches!(&e.message, Message::Snapshot(s) if s.vote.is_some())), "{got:?}");
        r.send("cond", Message::Assign(Assign { client: "a3".into(), group: "left".into(), lock: None }), 6);
        assert!(r.inbox("a3").iter().all(|e| !matches!(&e.message, Message::Snapshot(s) if s.vote.is_some())), "a guest still does not pass");
    }

    #[test]
    fn resume_replays_what_the_client_missed() {
        let mut r = room();
        r.send("cond", Message::Say(loose(r#"{"outlet":"left","text":"one"}"#)), 0);
        let seen = r.s.seq;
        r.drain();
        r.s.clients.get_mut("a1").unwrap().key = "k".into();
        r.s.leave("a1", 100);
        r.send("cond", Message::Say(loose(r#"{"outlet":"left","text":"two"}"#)), 200);
        r.send("cond", Message::Say(loose(r#"{"outlet":"right","text":"not yours"}"#)), 200);
        let resume = |key: Option<&str>| Resume { client: "a1".into(), seq: seen as i64, key: key.map(str::to_owned) };
        assert_eq!(r.s.resume(&resume(Some("k")), Role::Audience), Some(true));
        assert_eq!(r.s.resume(&resume(Some("k")), Role::Conductor), None, "same role only");
        assert_eq!(r.s.resume(&resume(Some("x")), Role::Audience), None, "its key only");
        assert_eq!(r.s.resume(&resume(None), Role::Audience), None);
        assert_eq!(r.s.departed_group("a1").as_deref(), Some("left"));
        r.add("a1", Role::Audience, Some("left"));
        let missed = r.s.missed("a1", seen);
        assert_eq!(missed.len(), 1);
        assert!(missed[0].contains("two"));
    }

    #[test]
    fn replay_log_is_bounded() {
        let mut r = room();
        r.s.clients.get_mut("a1").unwrap().key = "k".into();
        r.s.leave("a1", 0);
        for i in 0..(REPLAY_MESSAGES as i64 + 10) {
            r.send("cond", Message::Say(loose(r#"{"outlet":"left","text":"x"}"#)), i);
        }
        assert_eq!(r.s.resume(&Resume { client: "a1".into(), seq: 1, key: Some("k".into()) }, Role::Audience), Some(false), "too old: snapshot");
        // and by time: one message 5 min later drops the rest
        r.send("cond", Message::Say(loose(r#"{"outlet":"left","text":"late"}"#)), REPLAY_MS + 1_000);
        assert_eq!(r.s.log.len(), 1);
    }

    #[test]
    fn presence_and_assign() {
        let mut r = room();
        r.send("a1", Message::Ready(protocol::Empty {}), 0);
        let p = r.inbox("cond");
        let Message::Presence(p) = &p[0].message else { panic!() };
        assert_eq!(p.groups["left"], 3, "two phones + the left output");
        assert_eq!(p.ready, ["a1"]);
        r.send("cond", Message::Assign(Assign { client: "a2".into(), group: "right".into(), lock: None }), 0);
        assert_eq!(r.kinds("a2"), ["assign", "snapshot"]);
        assert_eq!(r.s.presence().groups["right"], 3);
    }

    /// #211: a deck's MIDI outputs reach the conductor in order, never the other decks, are not kept; the audience and
    /// the bridge may not send them
    #[test]
    fn deck_midi_goes_to_the_conductor() {
        let mut r = room();
        r.add("d1", Role::Musician, Some("decks"));
        r.add("d2", Role::Musician, Some("decks"));
        r.drain();
        let logged = r.s.log.len();
        let midi = |b: [u8; 3]| Message::DeckMidi(protocol::DeckMidi { msgs: vec![protocol::MidiBytes { bytes: b.to_vec() }] });
        r.send("d1", midi([0x90, 36, 100]), 0);
        r.send("d1", midi([0x80, 36, 0]), 1);
        let c = r.inbox("cond");
        let got: Vec<Vec<u8>> = c.iter().filter_map(|e| if let Message::DeckMidi(m) = &e.message { Some(m.msgs[0].bytes.clone()) } else { None }).collect();
        assert_eq!(got, vec![vec![0x90, 36, 100], vec![0x80, 36, 0]], "both, in order (not merged like values)");
        assert_eq!(c[0].from, "d1");
        assert!(r.inbox("d2").is_empty() && r.inbox("a1").is_empty());
        assert_eq!(r.s.log.len(), logged, "not kept for replay");
        r.send("a1", midi([0xB0, 1, 1]), 2);
        assert!(matches!(&r.inbox("a1")[0].message, Message::Error(e) if e.code == "authority"));
        assert!(r.inbox("cond").is_empty());
    }

    fn graph() -> protocol::DeckGraph {
        serde_json::from_str(r#"{"nodes":[{"id":"space","kind":"space"},{"id":"lfo","kind":"lfo"}],"links":[{"from":"lfo.out","to":"space.hue"}],"character":"catpope"}"#).unwrap()
    }

    fn values(pairs: &[(&str, f64)], mood: Option<&str>) -> Message {
        let values = pairs.iter().map(|(k, v)| (k.to_string(), vec![*v])).collect();
        Message::DeckValues(protocol::DeckValues { values, mood: mood.map(str::to_owned) })
    }

    /// #188 phase 4: a deck's graph reaches the conductor and stays for its snapshot; its values go to the conductor
    /// only (and to `to`), are folded, never logged; presence names the decks and the routes; a deck that leaves takes
    /// its being and its routes along
    #[test]
    fn decks_stream_their_beings() {
        let mut r = room();
        r.add("d1", Role::Musician, Some("decks"));
        r.add("d2", Role::Musician, Some("decks"));
        r.drain();
        r.send("d1", values(&[("lfo.rate", 2.0)], None), 0);
        assert!(matches!(&r.inbox("d1")[0].message, Message::Error(e) if e.code == "deck"), "the graph first");
        r.send("d1", Message::DeckGraph(graph()), 0);
        let c = r.inbox("cond");
        assert!(matches!(&c[0].message, Message::DeckGraph(g) if g.character.as_deref() == Some("catpope")));
        let Message::Presence(p) = &c[1].message else { panic!("{c:?}") };
        assert_eq!(p.decks.as_deref(), Some(&["d1".to_owned()][..]));
        assert!(r.inbox("d2").is_empty() && r.inbox("outL").is_empty() && r.inbox("a1").is_empty(), "to the conductor only");
        let logged = r.s.log.len();
        r.send("d1", values(&[("lfo.rate", 2.0), ("space.hue", 0.3)], Some("happy")), 10);
        let c = r.inbox("cond");
        assert!(matches!(&c[0].message, Message::DeckValues(v) if v.values["lfo.rate"] == [2.0] && c[0].from == "d1"));
        let Message::Presence(p) = &c[1].message else { panic!("a new route: {c:?}") };
        assert_eq!(p.routes.as_ref().unwrap(), &[Route { from: "d1".into(), to: "cond".into() }]);
        assert!(r.inbox("d2").is_empty());
        assert_eq!(r.s.log.len(), logged, "values are not kept for replay");
        r.send("d1", values(&[("space.hue", 0.4)], None), 20);
        assert_eq!(r.kinds("cond"), ["deck.values"], "a known route: no presence");
        // the snapshot folds every value and the last mood – the conductor's only
        let snap = r.s.snapshot_for(Role::Conductor, None);
        let d1 = &snap.decks.as_ref().unwrap()["d1"];
        assert_eq!((d1.values["lfo.rate"].clone(), d1.values["space.hue"].clone(), d1.mood.as_deref()), (vec![2.0], vec![0.4], Some("happy")));
        assert!(r.s.snapshot_for(Role::Output, Some("left")).decks.is_none());
        // a deck may send its values to another deck as well: a route between decks
        r.send("d2", Message::DeckGraph(graph()), 30);
        r.drain();
        r.s.handle("d2", Envelope::new("", values(&[("lfo.depth", 0.5)], None)).to(To::client("d1")), 40, 50);
        assert_eq!(r.kinds("d1"), ["deck.values"]);
        assert!(r.kinds("cond").contains(&"deck.values"), "the conductor sees every stream");
        let routes = r.s.presence().routes.unwrap();
        assert_eq!(routes.len(), 3, "{routes:?}");
        assert!(routes.contains(&Route { from: "d2".into(), to: "d1".into() }));
        // the rate: a burst of 15, then 30 / s
        r.drain();
        let skipped = r.rx["cond"].skipped();
        for i in 0..40 {
            r.send("d1", values(&[("space.hue", i as f64 / 40.0)], None), 1_000);
        }
        assert_eq!(r.s.dropped, 25);
        // #223: the 15 that passed wait in the conductor's outbox as one – the newest (14 / 40) wins
        let got = r.inbox("cond");
        assert!(matches!(&got[..], [e] if matches!(&e.message, Message::DeckValues(v) if v.values["space.hue"] == [14.0 / 40.0])), "{got:?}");
        assert_eq!(r.rx["cond"].skipped() - skipped, 14);
        r.send("d1", values(&[("space.hue", 0.9)], None), 1_100);
        assert_eq!(r.inbox("cond").len(), 1, "100 ms later: three tokens back");
        // audience phones and the bridge don't stream beings
        r.send("a1", Message::DeckGraph(graph()), 2_000);
        assert_eq!(r.kinds("a1"), ["error"]);
        // a deck that leaves
        r.s.leave("d1", 3_000);
        let p = r.s.presence();
        assert_eq!(p.decks.unwrap(), ["d2"]);
        assert!(p.routes.unwrap().iter().all(|x| x.from != "d1" && x.to != "d1"));
        assert!(!r.s.snapshot_for(Role::Conductor, None).decks.unwrap().contains_key("d1"));
    }

    fn push(decks: Option<Vec<&str>>) -> SceneSync {
        SceneSync {
            scene: "cathedral".into(),
            sets: Some(vec!["cathedral".into()]),
            characters: Some(vec!["catpope".into()]),
            scenes: None,
            beings: None,
            decks: decks.map(|d| d.into_iter().map(str::to_owned).collect()),
        }
    }

    fn synced(state: SyncState, missing: &[&str]) -> DeckSynced {
        DeckSynced {
            scene: "cathedral".into(),
            state,
            done: Some(2),
            total: Some(2),
            bytes: Some(10),
            ready: vec!["set:cathedral".into()],
            missing: missing.iter().map(|m| m.to_string()).collect(),
            why: None,
        }
    }

    /// #195: only the conductor pushes; the push reaches every deck (the group `decks`), not the outlets or the
    /// audience; it is kept for the snapshot of a deck that joins later, and for the conductor's
    #[test]
    fn scene_sync_reaches_the_decks_and_later_ones() {
        let mut r = room();
        r.add("d1", Role::Musician, Some(DECKS));
        r.add("d2", Role::Musician, Some(DECKS));
        r.drain();
        r.send("d1", Message::SceneSync(push(None)), 0);
        assert!(matches!(&r.inbox("d1")[0].message, Message::Error(x) if x.code == "authority"), "a deck may not push");
        assert!(r.inbox("d2").is_empty());
        assert!(r.s.snapshot_for(Role::Musician, Some(DECKS)).sync.is_none(), "a refused push is not kept");

        r.send("cond", Message::SceneSync(push(None)), 0);
        for d in ["d1", "d2"] {
            let e = r.inbox(d);
            assert!(matches!(&e[0].message, Message::SceneSync(s) if s.scene == "cathedral"), "{d}: {e:?}");
            assert_eq!(e[0].from, "cond");
        }
        for other in ["outL", "a1", "bridge"] {
            assert!(r.kinds(other).is_empty(), "{other}");
        }
        assert_eq!(r.s.log.back().map(|l| l.frame.text.contains("scene.sync")), Some(true), "logged for a resume");
        // a deck that joins later: in its snapshot; an outlet's screen and the audience: not
        assert_eq!(r.s.snapshot_for(Role::Musician, Some(DECKS)).sync, Some(push(None)));
        assert!(r.s.snapshot_for(Role::Output, Some("left")).sync.is_none());
        assert!(r.s.snapshot_for(Role::Audience, Some(DECKS)).sync.is_none());
        assert_eq!(r.s.snapshot_for(Role::Conductor, None).sync, Some(push(None)));
    }

    /// #195: a push to a `decks` list reaches only those decks (one copy each); a later deck isn't listed
    #[test]
    fn scene_sync_to_a_list() {
        let mut r = room();
        for d in ["d1", "d2", "d3"] {
            r.add(d, Role::Musician, Some(DECKS));
        }
        r.drain();
        r.send("cond", Message::SceneSync(push(Some(vec!["d1", "d3"]))), 0);
        assert_eq!(r.kinds("d1"), ["scene.sync"]);
        assert!(r.kinds("d2").is_empty());
        assert_eq!(r.kinds("d3"), ["scene.sync"]);
        assert!(r.s.snapshot_for(Role::Musician, Some(DECKS)).sync.is_none(), "a new client id is not on the list");
        assert!(r.s.sync_for(Some("d3"), Role::Musician, Some(DECKS)).is_some(), "a listed one by its id");
    }

    /// #195: a deck's answers go to the conductor, the last one is kept for its snapshot, ready shows in presence; a
    /// new push forgets the answers to the old one; a deck that leaves takes its answer along
    #[test]
    fn deck_synced_folds_for_the_conductor() {
        let mut r = room();
        r.add("d1", Role::Musician, Some(DECKS));
        r.add("d2", Role::Musician, Some(DECKS));
        r.send("cond", Message::SceneSync(push(None)), 0);
        r.drain();
        r.send("d1", Message::DeckSynced(synced(SyncState::Syncing, &[])), 0);
        let got = r.inbox("cond");
        assert!(got.iter().any(|e| matches!(&e.message, Message::DeckSynced(d) if d.state == SyncState::Syncing) && e.from == "d1"));
        assert!(r.kinds("d2").is_empty(), "to the conductor only");
        assert!(r.s.presence().ready.is_empty());
        r.send("d1", Message::DeckSynced(synced(SyncState::Ready, &[])), 0);
        r.send("d2", Message::DeckSynced(synced(SyncState::Missing, &["character:catpope"])), 0);
        assert_eq!(r.s.presence().ready, ["d1"]);
        let snap = r.s.snapshot_for(Role::Conductor, None).synced.unwrap();
        assert_eq!((snap["d1"].state, snap["d2"].missing.clone()), (SyncState::Ready, vec!["character:catpope".to_string()]));
        assert!(r.s.snapshot_for(Role::Musician, Some(DECKS)).synced.is_none(), "the conductor's view only");
        // the audience can't answer
        r.send("a1", Message::DeckSynced(synced(SyncState::Ready, &[])), 0);
        assert!(r.kinds("a1").contains(&"error"));
        // a deck leaves: its answer goes
        r.s.leave("d2", 1);
        assert!(!r.s.snapshot_for(Role::Conductor, None).synced.unwrap().contains_key("d2"));
        // a new push: the old answers are forgotten, nobody is ready for it yet
        r.send("cond", Message::SceneSync(SceneSync { scene: "sermon".into(), ..push(None) }), 2);
        assert!(r.s.snapshot_for(Role::Conductor, None).synced.is_none());
        assert!(r.s.presence().ready.is_empty());
        // a late answer to the old scene still reaches the conductor but isn't kept
        r.drain();
        r.send("d1", Message::DeckSynced(synced(SyncState::Ready, &[])), 3);
        assert_eq!(r.kinds("cond").first(), Some(&"deck.synced"));
        assert!(r.s.snapshot_for(Role::Conductor, None).synced.is_none());
    }

    /// #220: a deck's quality is kept and reaches the conductor in presence – again only when it changed; it goes when
    /// the deck leaves; the audience can't send one
    #[test]
    fn deck_quality_shows_in_presence() {
        let mut r = room();
        r.add("d1", Role::Musician, Some(DECKS));
        r.drain();
        let q = |level, frame| DeckQuality { level, scale: 0.9, auto: true, frame, ceiling: Some(protocol::QualityLevel::High) };
        r.send("d1", Message::DeckQuality(q(protocol::QualityLevel::High, 16.7)), 0);
        let got = r.inbox("cond");
        let Some(Message::Presence(p)) = got.iter().map(|e| &e.message).find(|m| matches!(m, Message::Presence(_))) else { panic!("{got:?}") };
        assert_eq!(p.quality.as_ref().unwrap()["d1"].level, protocol::QualityLevel::High);
        assert!(!r.kinds("cond").contains(&"deck.quality"), "not forwarded itself");
        r.send("d1", Message::DeckQuality(q(protocol::QualityLevel::High, 16.7)), 1);
        assert!(r.kinds("cond").is_empty(), "the same report: no presence");
        r.send("d1", Message::DeckQuality(q(protocol::QualityLevel::Medium, 24.0)), 2);
        assert_eq!(r.kinds("cond"), ["presence"]);
        assert_eq!(r.s.presence().quality.unwrap()["d1"].frame, 24.0);
        r.send("a1", Message::DeckQuality(q(protocol::QualityLevel::Low, 50.0)), 3);
        assert!(r.kinds("a1").contains(&"error"));
        assert!(!r.s.presence().quality.unwrap().contains_key("a1"));
        r.s.leave("d1", 4);
        assert!(r.s.presence().quality.unwrap().is_empty());
    }

    /// #478: the conductor's roles – each client is offered only those it may take, with how many are in each; a deck takes one
    /// or none itself and says its name; the conductor sees who sits where; a lock from above holds a deck there
    #[test]
    fn roles_are_offered_counted_taken_and_locked() {
        use protocol::{Account, Admits, Roles, ShowRole};
        let mut r = Room::new();
        r.add("cond", Role::Conductor, None);
        r.add("deck", Role::Output, Some("tenor"));
        r.add("phone", Role::Audience, None);
        r.s.clients.get_mut("phone").unwrap().device = Some("phone".into());
        r.add("bridge", Role::Bridge, None);
        r.drain();
        let role = |id: &str, admits: Option<Admits>| ShowRole { id: id.into(), label: Some(id.to_uppercase()), r#for: admits, here: None };
        let phones = Admits { device: Some(vec!["phone".into()]), ..Default::default() };
        let members = Admits { account: Some(vec![Account::Member]), approved: Some(true), ..Default::default() };
        let roles = vec![role("tenor", None), role("click", Some(phones)), role("baritone", Some(members))];
        r.send("cond", Message::Roles(Roles { roles, conductor: None }), 0);
        fn offered(r: &mut Room, id: &str) -> Vec<(String, i64)> {
            let mut told = r.inbox(id).into_iter().filter_map(|e| match e.message {
                Message::Roles(x) => Some(x.roles.into_iter().map(|o| (o.id, o.here.map_or(-1, |h| h as i64))).collect::<Vec<_>>()),
                _ => None,
            });
            told.next_back().unwrap_or_default()
        }
        let pairs = |v: &[(&str, i64)]| v.iter().map(|(a, b)| (a.to_string(), *b)).collect::<Vec<_>>();
        assert_eq!(offered(&mut r, "deck"), pairs(&[("tenor", 1)]), "a member's role and the phones' are not shown to a native deck");
        assert_eq!(offered(&mut r, "phone"), pairs(&[("tenor", 1), ("click", 0)]));
        assert_eq!(offered(&mut r, "cond").len(), 3, "the conductor sees every role");
        assert!(r.kinds("bridge").is_empty(), "a machine takes no role");

        // the phone takes click and says its name; the conductor sees `role: name`
        let take = |client: &str, group: &str| Message::Assign(Assign { client: client.into(), group: group.into(), lock: None });
        r.send("phone", take("phone", "click"), 1);
        assert_eq!(r.kinds("phone"), ["assign", "snapshot", "roles"]);
        assert_eq!(offered(&mut r, "cond").iter().find(|(id, _)| id == "click").unwrap().1, 1, "counted");
        assert!(r.kinds("deck").is_empty(), "the deck's offer did not change: nothing is told");
        r.send("phone", Message::Rename(protocol::Rename { client: "phone".into(), nick: "Mira".into() }), 2);
        let who = r.s.presence().who.unwrap();
        assert_eq!((who["phone"].group.as_deref(), who["phone"].nick.as_deref(), who["phone"].device.as_deref()), (Some("click"), Some("Mira"), Some("phone")));
        assert!(!who.contains_key("bridge") && !who.contains_key("cond"));
        r.drain();

        // what it may not take, and no one else's name
        r.send("phone", take("phone", "baritone"), 3);
        r.send("deck", take("deck", "click"), 3);
        r.send("deck", take("phone", "tenor"), 3);
        r.send("phone", Message::Rename(protocol::Rename { client: "deck".into(), nick: "x".into() }), 3);
        let codes = |r: &mut Room, id: &str| r.inbox(id).into_iter().filter_map(|e| match e.message { Message::Error(x) => Some(x.code), _ => None }).collect::<Vec<_>>();
        assert_eq!(codes(&mut r, "phone"), ["role", "authority"]);
        assert_eq!(codes(&mut r, "deck"), ["role", "role"]);
        assert_eq!(r.s.clients["phone"].group.as_deref(), Some("click"));

        // no role: the deck stays in the session in no group
        r.send("deck", take("deck", ""), 4);
        assert_eq!(r.kinds("deck"), ["assign", "snapshot", "roles"]);
        assert_eq!(r.s.clients["deck"].group, None);
        assert!(r.s.presence().who.unwrap()["deck"].group.is_none());

        // the conductor puts it in tenor with a lock: it cannot leave; an assign without the lock frees it
        r.send("cond", Message::Assign(Assign { client: "deck".into(), group: "tenor".into(), lock: Some(true) }), 5);
        r.drain();
        r.send("deck", take("deck", ""), 6);
        assert_eq!(codes(&mut r, "deck"), ["role"]);
        assert_eq!(r.s.presence().who.unwrap()["deck"].locked, Some(true));
        r.send("cond", Message::Assign(Assign { client: "deck".into(), group: "tenor".into(), lock: None }), 7);
        r.send("deck", take("deck", ""), 8);
        assert_eq!(r.s.clients["deck"].group, None, "free again");

        // a hello's group that is a role it may not take is not given; one it may is
        r.add("late", Role::Output, Some("baritone"));
        r.add("tenor2", Role::Output, Some("tenor"));
        assert_eq!((r.s.clients["late"].group.as_deref(), r.s.clients["tenor2"].group.as_deref()), (None, Some("tenor")));
        // only the conductor says the roles
        r.send("deck", Message::Roles(Roles { roles: vec![], conductor: None }), 9);
        assert_eq!(codes(&mut r, "deck"), ["authority"]);
        assert_eq!(r.s.roles().len(), 3);
    }

    #[test]
    fn nicknames() {
        let block = vec!["badword".to_owned()];
        assert_eq!(clean_nick(Some("  Mo  "), &block).as_deref(), Some("Mo"));
        assert_eq!(clean_nick(Some("abcdefghijklmnopqrstuvwxyz"), &block).unwrap().chars().count(), 24);
        assert_eq!(clean_nick(Some("xBadWordx"), &block), None);
        assert_eq!(clean_nick(Some("   "), &block), None);
        assert_eq!(clean_nick(None, &block), None);
    }
}
