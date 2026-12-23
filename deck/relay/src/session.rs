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

pub const REPLAY_MESSAGES: usize = 500;
pub const REPLAY_MS: i64 = 5 * 60 * 1000;
pub const AUDIENCE_RATE: f64 = 5.0;
const READER_STORY_RATE: f64 = 12.0;
const READER_STORY_BURST: f64 = 16.0;
pub const NICK_MAX: usize = 24;
pub const VALUES_RATE: f64 = 30.0;
const VALUES_BURST: f64 = 15.0;
pub const POSE_RATE: f64 = 120.0;
const POSE_BURST: f64 = 30.0;
pub const MOTION_RATE: f64 = 60.0;
const MOTION_BURST: f64 = 15.0;
pub const DECKS: &str = "decks";

#[derive(Debug, Clone)]
pub struct Client {
    pub role: Role,
    pub group: Option<String>,
    pub nick: Option<String>,
    pub ready: bool,
    pub outbox: Arc<Outbox>,
    pub key: String,
    pub up: bool,
    bucket: Bucket,
    reader_story: Bucket,
    values: Bucket,
    pose_t: Option<f64>,
    motion: Bucket,
    motion_t: Option<f64>,
    pub device: Option<String>,
    pub came: Option<String>,
    pub facts: Facts,
    pub locked: bool,
    offered: Option<Vec<ShowRole>>,
    told_conductor: Option<bool>,
    told_cameras: Option<Vec<protocol::LiveCamera>>,
}

impl Client {
    fn draft_discovery(&self) -> bool {
        self.role == Role::Audience && self.device.as_deref() == Some(protocol::DRAFT_DISCOVERY_DEVICE)
    }

    pub fn new(role: Role, group: Option<String>, nick: Option<String>, outbox: Arc<Outbox>, now: i64) -> Self {
        let bucket = Bucket { tokens: AUDIENCE_RATE, at: now, rate: AUDIENCE_RATE, burst: AUDIENCE_RATE };
        let reader_story = Bucket { tokens: READER_STORY_BURST, at: now, rate: READER_STORY_RATE, burst: READER_STORY_BURST };
        let values = match role {
            Role::Handheld | Role::Reader => Bucket { tokens: POSE_BURST, at: now, rate: POSE_RATE, burst: POSE_BURST },
            _ => Bucket { tokens: VALUES_BURST, at: now, rate: VALUES_RATE, burst: VALUES_BURST },
        };
        let came = group.clone();
        let motion = Bucket { tokens: MOTION_BURST, at: now, rate: MOTION_RATE, burst: MOTION_BURST };
        Client { role, group, nick, ready: false, outbox, key: String::new(), up: false, bucket, reader_story, values, pose_t: None, motion, motion_t: None, device: None, came, facts: Facts::default(), locked: false, offered: None, told_conductor: None, told_cameras: None }
    }
}

#[derive(Debug, Clone)]
struct Bucket {
    tokens: f64,
    at: i64,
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

#[derive(Debug)]
struct Logged {
    seq: u64,
    t: i64,
    from: String,
    to: Option<To>,
    frame: Arc<Frame>,
    voters: bool,
}

#[derive(Debug)]
struct Departed {
    role: Role,
    group: Option<String>,
    key: String,
    at: i64,
}

fn proves(key: &str, resume: &Resume) -> bool {
    !key.is_empty() && resume.key.as_deref().is_some_and(|k| bool::from(key.as_bytes().ct_eq(k.as_bytes())))
}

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

fn link_takes(c: &Client, role_seat: bool, message: &Message) -> bool {
    match c.up {
        true => role_seat || passes_up(message),
        false => goes_down(message),
    }
}

fn passes_up(m: &Message) -> bool {
    matches!(m, Message::DeckGraph(_) | Message::DeckValues(_) | Message::DeckSynced(_) | Message::MediaReady(_))
}

fn goes_down(m: &Message) -> bool {
    matches!(m, Message::Seat(_) | Message::Cell(_) | Message::Story(_) | Message::Address(_) | Message::Tempo(_) | Message::Flash(_) | Message::Panic(_))
}

fn comes_up(m: &Message) -> bool {
    passes_up(m) || matches!(m, Message::Story(_) | Message::SeatState(_) | Message::FlashReport(_) | Message::AddressAnswer(_) | Message::Ping(_))
}

pub fn targets<'a>(clients: impl Iterator<Item = (&'a String, &'a Client)>, from: &str, to: Option<&To>) -> Vec<String> {
    clients.filter(|(id, c)| reaches(id, c.role, c.group.as_deref(), from, to)).map(|(id, _)| id.clone()).collect()
}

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

pub fn clean_nick(nick: Option<&str>, blocklist: &[String]) -> Option<String> {
    let nick: String = nick?.trim().chars().filter(|c| !c.is_control()).take(NICK_MAX).collect();
    let lower = nick.to_lowercase();
    if nick.is_empty() || blocklist.iter().any(|b| !b.is_empty() && lower.contains(b.as_str())) {
        return None;
    }
    Some(nick)
}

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
    trimmed: u64,
    departed: HashMap<String, Departed>,
    state: Option<State>,
    cells: HashMap<String, Cell>,
    media: HashMap<String, MediaPreload>,
    say: HashMap<String, Loose>,
    pub vote: Option<OpenVote>,
    pub empty_since: Option<i64>,
    decks: HashMap<String, DeckState>,
    draft_sources: HashMap<String, protocol::DeckDraft>,
    routes: BTreeSet<(String, String)>,
    pub dropped: u64,
    sync: Option<SceneSync>,
    synced: HashMap<String, DeckSynced>,
    quality: HashMap<String, DeckQuality>,
    tempo: Option<Tempo>,
    leader: Option<String>,
    words: HashMap<String, SeatWord>,
    seats: HashMap<String, SeatState>,
    flash: Option<Flash>,
    reports: HashMap<String, protocol::FlashReport>,
    parent_word: Option<SeatWord>,
    parent_link: Option<bool>,
    roles: Vec<ShowRole>,
    story_asks: HashMap<String, i64>,
    driver: Option<String>,
    cameras: Cameras,
}

impl Session {
    fn next_seq(&mut self) -> u64 {
        self.seq += 1;
        self.seq
    }

    fn deliver(&mut self, from: &str, envelope: Envelope) -> (u64, Option<To>, Arc<Frame>, usize) {
        self.deliver_to(from, envelope, false)
    }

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
            let reached = if voters { self.is_voter(c) } else { reaches(id, c.role, c.group.as_deref(), from, to.as_ref()) || (c.up && passes) };
            if reached && linked && c.outbox.push(frame.clone(), t) {
                delivered += 1;
            }
        }
        (seq, to, frame, delivered)
    }

    pub fn publish(&mut self, from: &str, envelope: Envelope, now: i64) -> usize {
        self.publish_to(from, envelope, now, false)
    }

    fn publish_to(&mut self, from: &str, envelope: Envelope, now: i64, voters: bool) -> usize {
        let (seq, to, frame, delivered) = self.deliver_to(from, envelope, voters);
        self.log.push_back(Logged { seq, t: now, from: from.to_owned(), to, frame, voters });
        while self.log.len() > REPLAY_MESSAGES || self.log.front().is_some_and(|l| l.t < now - REPLAY_MS) {
            let dropped = self.log.pop_front().expect("non-empty");
            self.trimmed = dropped.seq;
        }
        delivered
    }

    fn relay_publish(&mut self, message: Message, to: Option<To>, now: i64) -> usize {
        let mut e = Envelope::new("relay", message);
        e.to = to;
        self.publish("relay", e, now)
    }

    fn publish_voters(&mut self, message: Message, now: i64) -> usize {
        self.publish_to("relay", Envelope::new("relay", message), now, true)
    }

    fn replays(&self, l: &Logged, id: &str, c: &Client) -> bool {
        reaches(id, c.role, c.group.as_deref(), &l.from, l.to.as_ref()) && (!l.voters || self.is_voter(c))
    }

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

    pub fn roles(&self) -> &[ShowRole] {
        &self.roles
    }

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
            if let Some(seat) = c.group.as_ref().filter(|_| c.role == Role::Seat && !c.up) {
                self.seats.entry(seat.clone()).or_default().online = Some(false);
            }
            self.departed.insert(id.to_owned(), Departed { role: c.role, group: c.group, key: c.key, at: now });
        }
        self.decks.remove(id);
        self.draft_sources.remove(id);
        self.story_asks.remove(id);
        if self.driver.as_deref() == Some(id) {
            self.drive(None, now);
        }
        if self.cameras.gone(id, now) {
            self.tell_cameras();
        }
        self.synced.remove(id);
        self.reports.remove(id);
        self.quality.remove(id);
        self.routes.retain(|(a, b)| a != id && b != id);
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

    pub fn take_over(&mut self, resume: &Resume, role: Role, now: i64) {
        let Some(old) = self.clients.get(&resume.client).filter(|c| c.role == role && proves(&c.key, resume)).map(|c| c.outbox.clone()) else { return };
        self.leave(&resume.client, now);
        old.end();
    }

    pub fn resume(&self, resume: &Resume, role: Role) -> Option<bool> {
        let d = self.departed.get(&resume.client)?;
        if d.role != role || !proves(&d.key, resume) {
            return None;
        }
        Some(resume.seq >= 0 && resume.seq as u64 >= self.trimmed)
    }

    pub fn deck_states(&self) -> &HashMap<String, DeckState> {
        &self.decks
    }

    pub fn departed_group(&self, id: &str) -> Option<String> {
        self.departed.get(id).and_then(|d| d.group.clone())
    }

    pub fn missed(&self, id: &str, after: u64) -> Vec<tokio_tungstenite::tungstenite::Utf8Bytes> {
        let Some(c) = self.clients.get(id) else { return vec![] };
        self.log
            .iter()
            .filter(|l| l.seq > after && self.replays(l, id, c))
            .map(|l| l.frame.text.clone())
            .collect()
    }

    pub fn replay(&mut self, id: &str, after: u64) {
        let Some(c) = self.clients.get(id) else { return };
        let t = Instant::now();
        for l in self.log.iter().filter(|l| l.seq > after && self.replays(l, id, c)) {
            c.outbox.push(l.frame.clone(), t);
        }
    }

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

    fn voter_ids(&self) -> Vec<String> {
        self.clients.iter().filter(|(_, c)| self.is_voter(c)).map(|(id, _)| id.clone()).collect()
    }

    fn all_voted(&self) -> bool {
        let Some(v) = self.vote.as_ref().filter(|v| v.held_at.is_none()) else { return false };
        let ids = self.voter_ids();
        !ids.is_empty() && ids.iter().all(|id| v.casts.contains_key(id))
    }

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
            flash: if all || matches!(role, Role::Seat | Role::Output) { self.flash.clone() } else { None },
            reports: if all && !self.reports.is_empty() { Some(self.reports.clone()) } else { None },
            driver: self.driver_for(role),
            seq: Some(self.seq as i64),
        }
    }

    pub fn snapshot_of(&self, id: &str) -> Snapshot {
        let Some(c) = self.clients.get(id) else { return Snapshot::default() };
        let mut snap = self.snapshot_for(c.role, c.group.as_deref());
        if snap.vote.is_none() && self.is_voter(c) {
            snap.vote = self.vote.as_ref().map(|v| v.open.clone());
        }
        snap
    }

    pub fn driver_for(&self, role: Role) -> Option<String> {
        matches!(role, Role::Reader | Role::Conductor | Role::Uplink).then(|| self.driver.clone()).flatten()
    }

    fn drive(&mut self, who: Option<String>, now: i64) {
        self.driver.clone_from(&who);
        self.relay_publish(Message::ReaderDrive(protocol::ReaderDrive { driver: who }), Some(To::role(Role::Reader)), now);
    }

    pub fn sync_for(&self, id: Option<&str>, role: Role, group: Option<&str>) -> Option<SceneSync> {
        let sync = self.sync.as_ref()?;
        let reaches = match &sync.decks {
            _ if matches!(role, Role::Conductor | Role::Uplink) => true,
            None => group == Some(DECKS) && matches!(role, Role::Musician | Role::Performer | Role::Output),
            Some(list) => id.is_some_and(|id| list.iter().any(|d| d == id)),
        };
        reaches.then(|| sync.clone())
    }

    pub fn presence(&self) -> Presence {
        let mut groups: HashMap<String, i64> = HashMap::new();
        let mut ready = vec![];
        let mut links = HashMap::new();
        for (id, c) in &self.clients {
            if c.draft_discovery() { continue; }
            if !matches!(c.role, Role::Conductor | Role::Bridge | Role::Uplink | Role::Seat) {
                *groups.entry(c.group.clone().unwrap_or_else(|| "-".into())).or_default() += 1;
            }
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

    pub fn handle(&mut self, id: &str, mut e: Envelope, now: i64, lead: i64) -> After {
        if self.cameras.expire(now) {
            self.tell_cameras();
        }
        let Some(sender) = self.clients.get_mut(id) else { return After::Nothing };
        let role = sender.role;
        let exceeded = match (role, &e.message) {
            (Role::Reader, Message::Story(_)) => (!sender.reader_story.take(now)).then_some(READER_STORY_RATE),
            (Role::Audience | Role::Reader, Message::HandPose(_)) => None,
            (Role::Audience | Role::Reader, _) => (!sender.bucket.take(now)).then_some(AUDIENCE_RATE),
            _ => None,
        };
        if let Some(rate) = exceeded {
            self.error(id, "rate", &format!("{rate} messages per second"));
            return After::Nothing;
        }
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
        let from_hand = matches!(e.message, Message::HandPose(_) | Message::HandMotion(_) | Message::HandState(_) | Message::HandRecord(_) | Message::HandRecenter(_));
        if role == Role::Handheld {
            if !(from_hand || matches!(e.message, Message::Ping(_) | Message::Ready(_))) {
                self.error(id, "authority", &format!("a handheld does not send {}", e.message.kind()));
                return After::Nothing;
            }
            if from_hand {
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
        if matches!(e.message, Message::ReaderDrive(_)) {
            self.error(id, "authority", "only a reader drives the story");
            return After::Nothing;
        }
        let uplink = role == Role::Uplink;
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
                self.relay_publish(Message::VoteOpen(v.clone()), Some(To::role(Role::Conductor)), now);
                match groups {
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
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Handheld));
                }
                self.publish(id, e, now);
            }
            Message::Tempo(t) => {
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
                if self.quality.get(id) != Some(q) {
                    self.quality.insert(id.to_owned(), q.clone());
                    self.tell_presence();
                }
            }
            Message::DeckMidi(_) => {
                if e.to.is_none() {
                    e.to = Some(To::role(Role::Conductor));
                }
                self.deliver(id, e);
            }
            Message::DeckListen(_) | Message::DeckEvents(_) => {
                if e.to.is_none() {
                    e.to = Some(To::group(DECKS));
                }
                self.deliver(id, e);
            }
            Message::DeckStory(_) => {
                if self.clients.get(id).is_some_and(|c| c.group.as_deref() == Some(DECKS)) {
                    self.story_asks.insert(id.to_owned(), now);
                } else {
                    self.error(id, "authority", "only a deck (the group decks) asks for the story");
                }
            }
            Message::React(_) | Message::Pickup(_) | Message::Devices(_) | Message::DeviceIn(_) => {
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

    fn hand_pose(&mut self, id: &str, e: Envelope, now: i64) {
        if self.fresh_pose(id, &e, now) {
            self.deliver(id, e);
        }
    }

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

    fn decks_and_conductors(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.clients.iter().filter(|(_, c)| matches!(c.role, Role::Conductor | Role::Uplink | Role::Output | Role::Performer | Role::Musician)).map(|(k, _)| k.clone()).collect();
        ids.sort();
        ids
    }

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
            Message::DeckValues(_) => {
                self.deliver(&from, e);
            }
            _ => {
                self.publish(&from, e, now);
            }
        }
    }

    pub fn parent_says(&mut self, mut e: Envelope, now: i64) {
        match &e.message {
            Message::Seat(w) => self.parent_word = Some(w.clone()),
            Message::Flash(f) => self.flash = Some(f.clone()),
            _ => {}
        }
        e.to = Some(To::role(Role::Conductor));
        self.publish(protocol::PARENT, e, now);
    }

    pub fn parent_word(&self) -> Option<&SeatWord> {
        self.parent_word.as_ref()
    }

    pub fn parent_online(&mut self, online: bool) {
        self.parent_link = Some(online);
        self.tell_presence();
    }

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

    fn take_role(&mut self, id: &str, a: &Assign) {
        let Some(c) = self.clients.get(id) else { return };
        match roles::refusal(self, id, c, &a.client, &a.group, a.lock) {
            Some(why) => self.error(id, "role", why),
            None => self.assign(a),
        }
    }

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

    fn cams(r: &mut Room, id: &str) -> Vec<Vec<protocol::LiveCamera>> {
        r.inbox(id).into_iter().filter_map(|e| if let Message::Cameras(c) = e.message { Some(c.cameras) } else { None }).collect()
    }

    fn holder_of(r: &Room, id: &str) -> Option<String> {
        r.s.cameras.holder(id).map(str::to_owned)
    }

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

        r.send("maya", claim("scene:duet", "km", false), 20);
        r.drain();
        r.s.leave("maya", 21);
        let seen = cams(&mut r, "ben");
        assert_eq!((seen[0][0].holder.as_deref(), seen[0][0].away), (Some("maya"), Some(true)), "held, away");
        r.add("maya2", Role::Reader, None);
        r.send("maya2", claim("scene:duet", "km", true), 22);
        assert_eq!(holder_of(&r, "scene:duet").as_deref(), Some("maya2"), "back by itself, no question");
        r.s.leave("maya2", 23);
        r.send("ben", claim("scene:duet", "kb", false), 24);
        r.add("maya3", Role::Reader, None);
        r.drain();
        r.send("maya3", claim("scene:duet", "km", true), 25);
        assert_eq!(holder_of(&r, "scene:duet").as_deref(), Some("ben"));
        assert_eq!(cams(&mut r, "maya3").last().unwrap()[0].holder.as_deref(), Some("ben"), "told again: taken over");

        let flash = Message::CameraFlash(protocol::CameraFlash { camera: "scene:duet > shot:crew".into(), settings: serde_json::from_str(r#"{"label":"Crew"}"#).unwrap() });
        r.send("cond", flash, 26);
        r.send("cond", Message::CameraForce(protocol::CameraForce { client: "ben".into(), camera: "scene:duet > shot:crew".into(), r#where: None }), 27);
        assert_eq!((holder_of(&r, "scene:duet"), holder_of(&r, "scene:duet > shot:crew").as_deref()), (None, Some("ben")));
        assert!(r.kinds("ben").contains(&"camera.flash"), "the forced phone hears what it now is");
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

    #[test]
    fn a_handheld_talks_to_the_conductor_and_hears_its_view() {
        let mut r = room();
        r.add("hand", Role::Handheld, None);
        r.drain();
        let pose = |t: f64, p: Vec<f64>| Message::HandPose(protocol::HandPose { t, p, q: vec![0.0, 0.0, 0.0, 1.0] });
        r.send("hand", pose(10.0, vec![0.0, 1.5, 0.0]), 1);
        r.send("hand", pose(5.0, vec![9.0, 9.0, 9.0]), 2);
        r.send("hand", pose(20.0, vec![0.0, 1.5]), 3);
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

        r.send("hand", live(9.0, 9.0), 3);
        r.send("hand", live(11.0, 9.0), 4);
        assert!(r.kinds("outL").is_empty(), "a stale sample is dropped");
        r.send("hand", Message::HandMotion(protocol::HandMotion { t: 12.0, status: protocol::MotionStatus::Live, v: vec![0.0; 3] }), 5);
        r.send("hand", Message::HandMotion(protocol::HandMotion { t: 13.0, status: protocol::MotionStatus::Denied, v: vec![0.0; 10] }), 5);
        r.send("hand", live(f64::NAN, 0.0), 5);
        assert_eq!(r.inbox("hand").iter().filter(|e| matches!(&e.message, Message::Error(x) if x.code == "motion")).count(), 3, "malformed: refused");
        assert!(r.kinds("outL").is_empty());

        r.send("hand", live(14.0, 0.1), 6);
        r.send("hand", Message::HandMotion(protocol::HandMotion { t: 15.0, status: protocol::MotionStatus::Denied, v: vec![] }), 7);
        let got: Vec<_> = r.inbox("outL").iter().filter_map(motion).collect();
        assert_eq!(got, [(14.0, protocol::MotionStatus::Live, Some(0.1)), (15.0, protocol::MotionStatus::Denied, None)]);
        assert!(r.s.log.iter().all(|l| !l.frame.text.as_str().contains("hand.motion")), "motion is never logged");

        for who in ["maya", "a1", "outL", "cond"] {
            r.drain();
            r.send(who, live(100.0, 0.0), 8);
            assert!(r.inbox(who).iter().any(|e| matches!(&e.message, Message::Error(x) if x.code == "authority")), "{who} is refused");
            assert!(r.kinds("outR").is_empty() && r.kinds("perf").is_empty(), "{who}'s motion reaches no deck");
        }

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
        r.send("maya", Message::HandMotion(protocol::HandMotion { t: 12.0, status: protocol::MotionStatus::Denied, v: vec![] }), 6);
        assert!(r.inbox("outL").iter().any(|e| matches!(&e.message, Message::HandMotion(m) if m.status == protocol::MotionStatus::Denied && m.v.is_empty())));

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
    fn reader_question_burst_reaches_the_conductor_and_asked_deck_in_order() {
        let mut r = room();
        r.add("phone", Role::Reader, None);
        r.add("asks", Role::Musician, Some(DECKS));
        r.send("phone", drive(), 0);
        r.send("asks", Message::DeckStory(protocol::Empty {}), 0);
        r.drain();
        let burst = [
            ("catpope-1-reveal", "showTextBox"),
            ("catpope-2-question-entry", "label"),
            ("catpope-2-question-answer-1", "addChoice"),
            ("catpope-2-question-answer-2", "addChoice"),
            ("catpope-2-question-show", "showChoices"),
            ("stay", "label"),
            ("stayed", "showMessage"),
            ("stay-end", "divert"),
            ("end", "label"),
            ("catpope-2-question-skip", "divert"),
            ("catpope-2-question-end", "label"),
        ];
        for (id, kind) in burst {
            let event = serde_json::json!({"id": id, "type": kind}).as_object().unwrap().clone();
            r.send("phone", Message::Story(event), 1000);
        }
        for recipient in ["cond", "asks"] {
            let received: Vec<(String, String)> = r.inbox(recipient).into_iter().filter_map(|envelope| match envelope.message {
                Message::Story(event) => Some((event["id"].as_str().unwrap().to_string(), event["type"].as_str().unwrap().to_string())),
                _ => None,
            }).collect();
            assert_eq!(received, burst.map(|(id, kind)| (id.to_string(), kind.to_string())), "{recipient}");
        }
        assert!(r.inbox("phone").iter().all(|e| !matches!(&e.message, Message::Error(x) if x.code == "rate")));
        assert!(r.kinds("outL").is_empty());
    }

    #[test]
    fn reader_story_and_control_budgets_are_independent_and_bounded() {
        let mut r = room();
        r.add("phone", Role::Reader, None);
        r.send("phone", drive(), 0);
        r.drain();
        for _ in 0..5 {
            r.send("phone", Message::Ping(protocol::Ping { t0: 1 }), 1_000);
        }
        assert_eq!(r.kinds("phone"), ["pong"; 5]);
        r.send("phone", Message::Ping(protocol::Ping { t0: 1 }), 1_000);
        assert!(matches!(&r.inbox("phone")[0].message, Message::Error(x) if x.code == "rate"));

        let story = || Message::Story(loose(r#"{ "type": "showMessage", "id": "ch3.start" }"#));
        for _ in 0..16 {
            r.send("phone", story(), 1_000);
        }
        assert_eq!(r.kinds("cond"), ["story"; 16]);
        assert!(r.kinds("phone").is_empty());
        assert!(r.kinds("outL").is_empty());
        for _ in 0..4 {
            r.send("phone", story(), 1_000);
        }
        assert!(r.kinds("cond").is_empty());
        let refused = r.inbox("phone");
        assert_eq!(refused.len(), 4);
        assert!(refused.iter().all(|e| matches!(&e.message, Message::Error(x) if x.code == "rate")));
        r.send("phone", story(), 1_083);
        assert!(r.kinds("cond").is_empty());
        assert!(matches!(&r.inbox("phone")[0].message, Message::Error(x) if x.code == "rate"));
        r.send("phone", story(), 1_084);
        assert_eq!(r.kinds("cond"), ["story"]);
        assert!(r.kinds("phone").is_empty());

        r.send("phone", Message::Ping(protocol::Ping { t0: 1 }), 1_084);
        assert!(matches!(&r.inbox("phone")[0].message, Message::Error(x) if x.code == "rate"));
        r.send("phone", Message::Ping(protocol::Ping { t0: 1 }), 1_200);
        assert_eq!(r.kinds("phone"), ["pong"]);
    }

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
        let lapse = protocol::LAPSE_MS as i64;
        r.send("phone", join(), lapse - 1);
        assert_eq!(r.kinds("asks"), ["story"]);
        r.send("phone", join(), lapse + 1);
        assert!(r.kinds("asks").is_empty(), "lapsed");
        r.send("asks", Message::DeckStory(protocol::Empty {}), lapse + 2);
        r.send("phone", join(), lapse + 1000);
        assert_eq!(r.kinds("asks"), ["story"], "asked again");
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

    fn drivers(r: &mut Room, id: &str) -> Vec<Option<String>> {
        r.inbox(id).into_iter().filter_map(|e| if let Message::ReaderDrive(d) = e.message { Some(d.driver) } else { None }).collect()
    }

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
        r.send("first", join(), 10);
        assert!(r.kinds("cond").is_empty() && r.kinds("asks").is_empty(), "an unclaimed reader's story reaches nobody");
        assert!(r.kinds("first").is_empty());
        assert_eq!(r.s.presence().driver, None);
        assert_eq!(r.s.snapshot_for(Role::Reader, None).driver, None);
        r.send("first", drive(), 1000);
        assert_eq!(drivers(&mut r, "first"), [Some("first".to_string())]);
        assert_eq!(drivers(&mut r, "second"), [Some("first".to_string())], "a newcomer knows a claim would take over");
        assert_eq!(r.s.snapshot_for(Role::Reader, None).driver.as_deref(), Some("first"), "so does a reader that joins later");
        assert_eq!(r.kinds("cond"), ["presence"], "the conductor sees it in presence");
        r.send("first", join(), 1100);
        assert_eq!(r.kinds("cond"), ["story"]);
        assert_eq!(r.kinds("asks"), ["story"]);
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
        r.s.leave("second", 3000);
        assert_eq!(drivers(&mut r, "first"), [None]);
        assert_eq!(r.s.presence().driver, None, "presence shows no driver");
        assert!(r.inbox("cond").iter().any(|e| matches!(&e.message, Message::Presence(p) if p.driver.is_none() && p.readers.as_ref().is_some_and(|x| x.len() == 1))));
        r.send("first", join(), 3100);
        assert!(r.kinds("cond").is_empty(), "nobody drives: nobody hears");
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
        r.send("outL", Message::Snapshot(Snapshot::default()), 0);
        assert_eq!(r.kinds("outL"), ["error"]);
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
        r.send("a1", Message::React(protocol::React { kind: "applause".into() }), 1_200);
        assert_eq!(r.kinds("cond"), ["react"]);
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
        r.send("cond", Message::Panic(Panic { black: Some(true), stop: None }), 0);
        let o = r.s.snapshot_for(Role::Output, Some("left"));
        assert_eq!(o.cells.unwrap()["left"].mode, CellMode::Black);
    }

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

    fn vote_where(groups: Option<Vec<&str>>, filter: &str) -> VoteOpen {
        VoteOpen { r#where: Some(serde_json::from_str(filter).unwrap()), show: Some(true), ..vote(VoteRule::Majority, groups) }
    }

    fn cast_v1(r: &mut Room, id: &str, option: i64) {
        r.send(id, Message::VoteCast(VoteCast { vote: "v1".into(), option }), 10);
    }

    impl Room {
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
        let snap = r.s.snapshot_for(Role::Conductor, None);
        let d1 = &snap.decks.as_ref().unwrap()["d1"];
        assert_eq!((d1.values["lfo.rate"].clone(), d1.values["space.hue"].clone(), d1.mood.as_deref()), (vec![2.0], vec![0.4], Some("happy")));
        assert!(r.s.snapshot_for(Role::Output, Some("left")).decks.is_none());
        r.send("d2", Message::DeckGraph(graph()), 30);
        r.drain();
        r.s.handle("d2", Envelope::new("", values(&[("lfo.depth", 0.5)], None)).to(To::client("d1")), 40, 50);
        assert_eq!(r.kinds("d1"), ["deck.values"]);
        assert!(r.kinds("cond").contains(&"deck.values"), "the conductor sees every stream");
        let routes = r.s.presence().routes.unwrap();
        assert_eq!(routes.len(), 3, "{routes:?}");
        assert!(routes.contains(&Route { from: "d2".into(), to: "d1".into() }));
        r.drain();
        let skipped = r.rx["cond"].skipped();
        for i in 0..40 {
            r.send("d1", values(&[("space.hue", i as f64 / 40.0)], None), 1_000);
        }
        assert_eq!(r.s.dropped, 25);
        let got = r.inbox("cond");
        assert!(matches!(&got[..], [e] if matches!(&e.message, Message::DeckValues(v) if v.values["space.hue"] == [14.0 / 40.0])), "{got:?}");
        assert_eq!(r.rx["cond"].skipped() - skipped, 14);
        r.send("d1", values(&[("space.hue", 0.9)], None), 1_100);
        assert_eq!(r.inbox("cond").len(), 1, "100 ms later: three tokens back");
        r.send("a1", Message::DeckGraph(graph()), 2_000);
        assert_eq!(r.kinds("a1"), ["error"]);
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
        assert_eq!(r.s.snapshot_for(Role::Musician, Some(DECKS)).sync, Some(push(None)));
        assert!(r.s.snapshot_for(Role::Output, Some("left")).sync.is_none());
        assert!(r.s.snapshot_for(Role::Audience, Some(DECKS)).sync.is_none());
        assert_eq!(r.s.snapshot_for(Role::Conductor, None).sync, Some(push(None)));
    }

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
        r.send("a1", Message::DeckSynced(synced(SyncState::Ready, &[])), 0);
        assert!(r.kinds("a1").contains(&"error"));
        r.s.leave("d2", 1);
        assert!(!r.s.snapshot_for(Role::Conductor, None).synced.unwrap().contains_key("d2"));
        r.send("cond", Message::SceneSync(SceneSync { scene: "sermon".into(), ..push(None) }), 2);
        assert!(r.s.snapshot_for(Role::Conductor, None).synced.is_none());
        assert!(r.s.presence().ready.is_empty());
        r.drain();
        r.send("d1", Message::DeckSynced(synced(SyncState::Ready, &[])), 3);
        assert_eq!(r.kinds("cond").first(), Some(&"deck.synced"));
        assert!(r.s.snapshot_for(Role::Conductor, None).synced.is_none());
    }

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

        r.send("phone", take("phone", "baritone"), 3);
        r.send("deck", take("deck", "click"), 3);
        r.send("deck", take("phone", "tenor"), 3);
        r.send("phone", Message::Rename(protocol::Rename { client: "deck".into(), nick: "x".into() }), 3);
        let codes = |r: &mut Room, id: &str| r.inbox(id).into_iter().filter_map(|e| match e.message { Message::Error(x) => Some(x.code), _ => None }).collect::<Vec<_>>();
        assert_eq!(codes(&mut r, "phone"), ["role", "authority"]);
        assert_eq!(codes(&mut r, "deck"), ["role", "role"]);
        assert_eq!(r.s.clients["phone"].group.as_deref(), Some("click"));

        r.send("deck", take("deck", ""), 4);
        assert_eq!(r.kinds("deck"), ["assign", "snapshot", "roles"]);
        assert_eq!(r.s.clients["deck"].group, None);
        assert!(r.s.presence().who.unwrap()["deck"].group.is_none());

        r.send("cond", Message::Assign(Assign { client: "deck".into(), group: "tenor".into(), lock: Some(true) }), 5);
        r.drain();
        r.send("deck", take("deck", ""), 6);
        assert_eq!(codes(&mut r, "deck"), ["role"]);
        assert_eq!(r.s.presence().who.unwrap()["deck"].locked, Some(true));
        r.send("cond", Message::Assign(Assign { client: "deck".into(), group: "tenor".into(), lock: None }), 7);
        r.send("deck", take("deck", ""), 8);
        assert_eq!(r.s.clients["deck"].group, None, "free again");

        r.add("late", Role::Output, Some("baritone"));
        r.add("tenor2", Role::Output, Some("tenor"));
        assert_eq!((r.s.clients["late"].group.as_deref(), r.s.clients["tenor2"].group.as_deref()), (None, Some("tenor")));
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
