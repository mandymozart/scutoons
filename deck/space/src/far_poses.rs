//! Targets on another deck through the relay (#1242, unit 3 of #680): a "points at" control's target address
//! `deck:<role> > [scene:<id> > ]<thing>` (rig/address.rs `Aim`) resolves where that deck shows the thing, put into this
//! deck's space through the decks' known placement. The rules of both sides, platform-free: the frame asks and answers
//! through a `Board`, the link thread (far.rs `Side`) moves the positions over the relay.
//!
//! - **Placement.** A deck's placement is its pose in the venue's one frame: where its stage's origin stands and how far
//!   it is turned about the up axis (`Placement`). A known placement comes from a source (#681: a room map, GPS,
//!   tracking; a host hands it to the board, `Board::place`); where none is known, the deck's **manual offset** stands in
//!   – one plain value per deck, `offset` in its deck.toml (`offset = { at = [x, y, z], yaw = 0 }`), read once into the
//!   process's board (`Board::set_offset`), and a known placement overwrites it (owner 2026-12-02 [scenes] and 2026-12-13
//!   on #1242: *"Also a manual offset"*; geo location and in-real-life positions replace it later). A deck with neither is
//!   not placed: nothing on another deck can be pointed at from it, and what it shows cannot be pointed at from another.
//! - **Asking.** The frame names the other decks' targets its camera points at (`Board::ask`); the link asks the relay
//!   for them with the far events' one `deck.listen` (far.rs), each as `/` + the target's written form
//!   (`/deck:left > character:catpope`) – the leading `/` keeps it apart from a canvas event (`deck:<deck>/story:…`).
//! - **Answering.** The deck a target names (its `deck:` place is this deck's name) learns the thing's local form
//!   (`character:catpope`), the frame says where it stands on its stage now (`Board::show`; none: not shown), and the link
//!   sends it to whoever asked as `target.pose` events at most every `POSE_MS` (latest wins, never a backlog): when it
//!   moved `POSE_EPS`, and every `KEEP_MS` anyway, so a still thing is not taken for a gone one. The event carries the
//!   sender's placement too, or none.
//! - **Arriving.** The receiver turns the position into its own space: the sender's placement into the venue, its own out
//!   of it (`Board::find`). When it cannot – the relay is down, either deck has neither a known placement nor a manual
//!   offset, nothing arrived for `QUIET_MS`, the other deck does not show the thing – it gets the reason in one sentence,
//!   and the control holds its last value (space/dop `Targets`): it never jumps.
use crate::relay::Client;
use crate::rig::address::Aim;
use protocol::DeckEvent;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

/// the wire name a target's position rides on (`deck.events`); never an engine's event name – the link takes it before
/// the far inlets see it
pub const POSE_EVENT: &str = "target.pose";
/// a target's position goes out at most this often (ms): a low rate, the receiver's camera glides between
pub const POSE_MS: f64 = 100.0;
/// and at least this often while it is asked for, moved or not (ms)
pub const KEEP_MS: f64 = 1000.0;
/// a target nothing arrived for within this long (ms) is taken as not sent
pub const QUIET_MS: f64 = 3.0 * KEEP_MS;
/// how far (m) a target must move before its next position goes out
pub const POSE_EPS: f32 = 0.005;

/// A deck's known placement: its stage's origin in the venue's one frame (m, y up) and its turn about the up axis
/// (degrees, the venue's x towards its z).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Placement {
    pub at: [f32; 3],
    #[serde(default)]
    pub yaw: f32,
}

impl Placement {
    /// a point of this deck's space in the venue's frame
    pub fn to_venue(&self, p: [f32; 3]) -> [f32; 3] {
        let (s, c) = self.yaw.to_radians().sin_cos();
        [c * p[0] + s * p[2] + self.at[0], p[1] + self.at[1], -s * p[0] + c * p[2] + self.at[2]]
    }

    /// a point of the venue's frame in this deck's space
    pub fn from_venue(&self, v: [f32; 3]) -> [f32; 3] {
        let d = [v[0] - self.at[0], v[1] - self.at[1], v[2] - self.at[2]];
        let (s, c) = self.yaw.to_radians().sin_cos();
        [c * d[0] - s * d[2], d[1], s * d[0] + c * d[2]]
    }
}

/// the address a target on another deck is asked for and sent under: `/` + its written form
pub fn wire(aim: &Aim) -> String {
    format!("/{aim}")
}

/// the local form (`scene:nave > spot:altar`) of a wire address naming a target on the deck `name`; none for another's
fn local(address: &str, name: &str) -> Option<String> {
    let aim = Aim::parse(address.strip_prefix('/')?).ok()?;
    (aim.deck.as_deref() == Some(name)).then(|| Aim { deck: None, ..aim }.to_string())
}

/// what last arrived for a target on another deck
#[derive(Debug, Clone, Copy)]
struct Heard {
    /// where it stands on that deck's stage; none: that deck does not show it now
    at: Option<[f32; 3]>,
    /// that deck's placement; none: it has none
    from: Option<Placement>,
    /// the link's clock (ms)
    when: f64,
}

#[derive(Default)]
struct State {
    /// this deck's known placement (a source's, #681)
    placement: Option<Placement>,
    /// this deck's manual offset: its placement where none is known
    offset: Option<Placement>,
    /// a link polls the board (none polls: no relay at all)
    linked: bool,
    /// the link is joined to the relay
    relay: bool,
    /// the link's clock at its last poll (ms)
    now: f64,
    /// the other decks' targets the frame points at, written forms
    asking: Vec<String>,
    /// this deck's things other decks asked for, local forms
    asked: Vec<String>,
    /// where the frame last said they stand (none: not shown)
    shown: BTreeMap<String, Option<[f32; 3]>>,
    /// what arrived for the targets asked, by written form
    heard: BTreeMap<String, Heard>,
}

impl State {
    /// the known placement, else the manual offset
    fn own(&self) -> Option<Placement> {
        self.placement.or(self.offset)
    }
}

/// Between a deck's frame and its link thread: what each asks and answers. One per deck process (`board`); a test makes
/// its own.
#[derive(Default)]
pub struct Board {
    state: Mutex<State>,
}

/// the deck process's one board: the frame's space and the link's far side meet here; the deck's manual offset from its
/// deck.toml (`DECK_TOML`, deck-native's live/config.rs path rule)
pub fn board() -> Arc<Board> {
    static BOARD: OnceLock<Arc<Board>> = OnceLock::new();
    BOARD
        .get_or_init(|| {
            let board = Board::default();
            let path = std::env::var_os("DECK_TOML").map(std::path::PathBuf::from).unwrap_or_else(|| DECK_TOML.into());
            if let Ok(text) = std::fs::read_to_string(&path) {
                match offset_of(&text) {
                    Ok(offset) => board.set_offset(offset),
                    Err(e) => tracing::warn!("{}: {e}", path.display()),
                }
            }
            Arc::new(board)
        })
        .clone()
}

/// where a deck's deck.toml is when `DECK_TOML` does not say (deck-native live/config.rs)
pub const DECK_TOML: &str = "/var/lib/deck/deck.toml";

/// A deck's manual offset from its deck.toml's text: `offset = { at = [x, y, z], yaw = degrees }`; none when it has none.
pub fn offset_of(text: &str) -> Result<Option<Placement>, String> {
    #[derive(Deserialize)]
    struct Keys {
        #[serde(default)]
        offset: Option<Placement>,
    }
    toml::from_str::<Keys>(text).map(|k| k.offset).map_err(|e| format!("its manual offset (`offset = {{ at = [x, y, z], yaw = 0 }}`) does not read: {e}"))
}

impl Board {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// this deck's known placement from a source (none: none known); it overwrites the manual offset
    pub fn place(&self, placement: Option<Placement>) {
        self.state().placement = placement;
    }

    /// this deck's manual offset (none: none set), its placement while none is known
    pub fn set_offset(&self, offset: Option<Placement>) {
        self.state().offset = offset;
    }

    /// this deck's placement: the known one, else its manual offset
    pub fn placement(&self) -> Option<Placement> {
        self.state().own()
    }

    /// the frame: the targets on other decks its camera points at now (written forms; others are left out)
    pub fn ask(&self, aims: &[String]) {
        let mut asking: Vec<String> = aims.iter().filter_map(|a| Aim::parse(a).ok().filter(|a| a.deck.is_some())).map(|a| a.to_string()).collect();
        asking.sort();
        asking.dedup();
        let mut s = self.state();
        if s.asking != asking {
            s.heard.retain(|k, _| asking.contains(k));
            s.asking = asking;
        }
    }

    /// the frame: this deck's things other decks ask for now (local forms), to say where each stands
    pub fn asked(&self) -> Vec<String> {
        self.state().asked.clone()
    }

    /// the frame: where the things asked for stand on its stage now (none: not shown)
    pub fn show(&self, shown: impl IntoIterator<Item = (String, Option<[f32; 3]>)>) {
        self.state().shown = shown.into_iter().collect();
    }

    /// Where a target on another deck stands in this deck's space now, or why it cannot be pointed at, in one sentence.
    pub fn find(&self, aim: &Aim) -> Result<[f32; 3], String> {
        let Some(deck) = aim.deck.as_deref() else { return Err(format!("'{aim}' is on this deck")) };
        let s = self.state();
        if !s.linked || !s.relay {
            return Err(format!("the relay is down, so deck {deck} cannot be reached"));
        }
        let Some(own) = s.own() else { return Err(format!("this deck has no known placement and no manual offset, so nothing on deck {deck} can be pointed at")) };
        let heard = s.heard.get(&aim.to_string()).filter(|h| s.now - h.when <= QUIET_MS);
        let Some(h) = heard else { return Err(format!("deck {deck} sends no position for it (not in the session, or it does not answer)")) };
        let Some(from) = h.from else { return Err(format!("deck {deck} has no known placement and no manual offset, so nothing on it can be pointed at")) };
        let Some(at) = h.at else { return Err(format!("deck {deck} does not show {} now", Aim { deck: None, ..aim.clone() })) };
        Ok(own.from_venue(from.to_venue(at)))
    }
}

/// what went out last for one target to one client: where, the placement with it, when (ms)
type Sent = (Option<[f32; 3]>, Option<Placement>, f64);

/// The link thread's half (far.rs `Side` holds it): who asked this deck for which of its things, what went out to each,
/// what this deck asks for.
pub struct Poses {
    board: Arc<Board>,
    /// client → ((wire address, local form) pairs, when it last asked)
    subs: HashMap<String, (Vec<(String, String)>, f64)>,
    /// (client, wire address) → what went out last and when
    sent: HashMap<(String, String), Sent>,
    /// the last poll that sent (ms)
    sent_at: f64,
    /// the addresses last asked of the relay
    asking: Vec<String>,
}

impl Default for Poses {
    fn default() -> Poses {
        Poses::new(board())
    }
}

impl Poses {
    pub fn new(board: Arc<Board>) -> Poses {
        Poses { board, subs: HashMap::new(), sent: HashMap::new(), sent_at: f64::NEG_INFINITY, asking: Vec::new() }
    }

    /// the wire addresses this deck asks the relay for
    pub fn addresses(&self) -> Vec<String> {
        self.board.state().asking.iter().filter_map(|a| Aim::parse(a).ok()).map(|a| wire(&a)).collect()
    }

    /// another deck's `deck.listen`: the targets it names on this deck (`name`) are served from now on
    pub fn listen(&mut self, name: Option<&str>, client: &str, addresses: &[String], now: f64) {
        let mine: Vec<(String, String)> = name.map(|n| addresses.iter().filter_map(|a| local(a, n).map(|l| (a.clone(), l))).collect()).unwrap_or_default();
        if mine.is_empty() {
            self.subs.remove(client);
        } else {
            self.subs.insert(client.to_string(), (mine, now));
        }
        self.publish_asked();
    }

    fn publish_asked(&self) {
        let asked: BTreeSet<String> = self.subs.values().flat_map(|(pairs, _)| pairs.iter().map(|(_, l)| l.clone())).collect();
        self.board.state().asked = asked.into_iter().collect();
    }

    /// `deck.events` that arrived: the targets' positions go to the board; the others come back
    pub fn take(&mut self, events: Vec<DeckEvent>, now: f64) -> Vec<DeckEvent> {
        let (poses, rest): (Vec<DeckEvent>, Vec<DeckEvent>) = events.into_iter().partition(|e| e.name == POSE_EVENT);
        if !poses.is_empty() {
            let mut s = self.board.state();
            for e in poses {
                let Some(aim) = e.address.strip_prefix('/').and_then(|a| Aim::parse(a).ok()).map(|a| a.to_string()) else { continue };
                if !s.asking.contains(&aim) {
                    continue;
                }
                let p = |k: &str| e.props.get(k).map(|v| *v as f32);
                let at = match (p("x"), p("y"), p("z")) {
                    (Some(x), Some(y), Some(z)) => Some([x, y, z]),
                    _ => None,
                };
                let from = match (p("px"), p("py"), p("pz")) {
                    (Some(x), Some(y), Some(z)) => Some(Placement { at: [x, y, z], yaw: p("pyaw").unwrap_or(0.0) }),
                    _ => None,
                };
                s.heard.insert(aim, Heard { at, from, when: now });
            }
        }
        rest
    }

    /// Each poll: the relay's state and the link's clock to the board, the positions due out to whoever asked; true when
    /// what this deck asks for changed (the link asks the relay again).
    pub fn poll(&mut self, c: &mut Client, now: f64) -> bool {
        let (shown, placement) = {
            let mut s = self.board.state();
            s.linked = true;
            s.relay = c.joined();
            s.now = now;
            (s.shown.clone(), s.own())
        };
        let asking = self.addresses();
        let changed = asking != self.asking;
        self.asking = asking;
        let before = self.subs.len();
        self.subs.retain(|_, (_, at)| now - *at < crate::far::LAPSE_MS);
        if self.subs.len() != before {
            self.publish_asked();
        }
        if now - self.sent_at < POSE_MS {
            return changed;
        }
        self.sent_at = now;
        self.sent.retain(|(client, _), _| self.subs.contains_key(client));
        let mut clients: Vec<&String> = self.subs.keys().collect();
        clients.sort();
        for client in clients {
            let mut events = Vec::new();
            for (address, thing) in &self.subs[client].0 {
                // the frame has not looked yet: nothing to say
                let Some(&at) = shown.get(thing) else { continue };
                let key = (client.clone(), address.clone());
                let due = match self.sent.get(&key) {
                    None => true,
                    Some((was, from, when)) => now - when >= KEEP_MS || *from != placement || moved(*was, at),
                };
                if !due {
                    continue;
                }
                self.sent.insert(key, (at, placement, now));
                events.push(pose_event(address, at, placement));
            }
            c.events(client, events);
        }
        changed
    }
}

/// whether a target moved enough to go out again (shown or gone counts)
fn moved(was: Option<[f32; 3]>, now: Option<[f32; 3]>) -> bool {
    match (was, now) {
        (Some(a), Some(b)) => a.iter().zip(b).any(|(x, y)| (x - y).abs() > POSE_EPS),
        (a, b) => a.is_some() != b.is_some(),
    }
}

/// a target's position as the wire carries it: `x y z` where it stands (none: not shown), `px py pz pyaw` the sender's
/// placement (none: it has none)
fn pose_event(address: &str, at: Option<[f32; 3]>, placement: Option<Placement>) -> DeckEvent {
    let mut props = HashMap::new();
    if let Some(at) = at {
        for (k, v) in ["x", "y", "z"].into_iter().zip(at) {
            props.insert(k.to_string(), f64::from(v));
        }
    }
    if let Some(p) = placement {
        for (k, v) in ["px", "py", "pz", "pyaw"].into_iter().zip([p.at[0], p.at[1], p.at[2], p.yaw]) {
            props.insert(k.to_string(), f64::from(v));
        }
    }
    DeckEvent { address: address.to_string(), name: POSE_EVENT.to_string(), props, dur_s: None, origin: None, trail: None, rounds: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::far::Side;
    use crate::relay::{Options, Out, DECKS};
    use protocol::Role;

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-4)
    }

    fn joined(client: &str) -> Client {
        let mut c = Client::new(Options::new("ws://h:7700/live/CATH", Role::Musician, Some(DECKS))).unwrap();
        c.start(0.0);
        c.opened(0.0);
        c.text(0.0, &format!(r#"{{"v":1,"seq":1,"from":"relay","kind":"welcome","p":{{"client":"{client}","snapshot":{{}},"now":0}}}}"#));
        c.take();
        c
    }

    /// what a client sent, as the relay hands it on: each `deck.listen` and `deck.events` message
    fn sent(c: &mut Client, from: &str) -> Vec<Out> {
        c.take()
            .into_iter()
            .filter_map(|o| if let Out::Send(t) = o { serde_json::from_str::<serde_json::Value>(&t).ok() } else { None })
            .filter_map(|v| match v["kind"].as_str()? {
                "deck.listen" => Some(Out::Listen { client: from.into(), addresses: serde_json::from_value(v["p"]["addresses"].clone()).ok()? }),
                "deck.events" => Some(Out::Events { client: from.into(), events: serde_json::from_value(v["p"]["events"].clone()).ok()? }),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_placement_turns_a_point_into_the_venue_and_back() {
        let p = Placement { at: [10.0, 0.0, -2.0], yaw: 90.0 };
        assert!(near(p.to_venue([1.0, 1.5, 0.0]), [10.0, 1.5, -3.0]), "a quarter turn: its x is the venue's -z");
        for q in [[0.0, 0.0, 0.0], [1.0, 2.0, 3.0], [-4.0, 0.5, 7.0]] {
            assert!(near(p.from_venue(p.to_venue(q)), q), "{q:?} there and back");
        }
    }

    #[test]
    fn a_wire_address_names_the_thing_on_its_deck_alone() {
        assert_eq!(local("/deck:left > scene:nave > spot:altar", "left").as_deref(), Some("scene:nave > spot:altar"));
        assert_eq!(local("/deck:left > character:catpope", "right"), None, "another deck's");
        assert_eq!(local("deck:left/story:chapter:x/s/r#canvas.failed", "left"), None, "a canvas event is no target");
        assert_eq!(local("/deck:left/scene:x/character:boy/voice:seq.notes", "left"), None, "nor a rig port");
    }

    /// #1242's check: a target on another deck follows where that deck shows it, through the relay and both decks'
    /// placements; with the relay down or no placement it names its reason
    #[test]
    fn a_target_on_another_deck_follows_its_published_position() {
        const AIM: &str = "deck:left > character:catpope";
        // left shows catpope; right's camera points at it
        let (left_board, right_board) = (Arc::new(Board::default()), Arc::new(Board::default()));
        let (mut lc, mut rc) = (joined("c-left"), joined("c-right"));
        let mut left = Side::with_poses(Poses::new(left_board.clone()));
        let mut right = Side::with_poses(Poses::new(right_board.clone()));
        left.story_home(Some("left".into()), Vec::new(), &mut lc, 0.0);
        let aim = Aim::parse(AIM).unwrap();
        // the frame asks before the link ever polled: no relay
        right_board.ask(&[AIM.to_string(), "character:boy".into()]);
        assert!(right_board.find(&aim).unwrap_err().contains("the relay is down"));
        // right's link asks the relay for it, left's hears the ask
        right.poll(&mut rc, 0.0);
        for o in sent(&mut rc, "c-right") {
            left.hear(&o, 10.0);
        }
        assert_eq!(left_board.asked(), ["character:catpope"], "left's frame learns what to say");
        left_board.show([("character:catpope".to_string(), Some([1.0, 1.2, 0.0]))]);
        // neither deck is placed: the position goes out, it cannot be pointed at
        left.poll(&mut lc, 100.0);
        let carry = |lc: &mut Client, right: &mut Side, at: f64| {
            for o in sent(lc, "c-left") {
                right.hear(&o, at);
            }
        };
        carry(&mut lc, &mut right, 100.0);
        right.poll(&mut rc, 100.0);
        assert!(right_board.find(&aim).unwrap_err().contains("this deck has no known placement"));
        // right has a manual offset: it stands in for a known placement
        right_board.set_offset(Some(Placement { at: [0.0, 0.0, 10.0], yaw: 180.0 }));
        assert!(right_board.find(&aim).unwrap_err().contains("deck left has no known placement and no manual offset"));
        // left is placed: its next position carries it, and right finds catpope in its own space
        left_board.place(Some(Placement { at: [0.0, 0.0, 0.0], yaw: 0.0 }));
        left.poll(&mut lc, 200.0);
        carry(&mut lc, &mut right, 200.0);
        right.poll(&mut rc, 200.0);
        let at = right_board.find(&aim).expect("found through both placements");
        assert!(near(at, [-1.0, 1.2, 10.0]), "venue (1, 1.2, 0) seen from a deck at z 10 turned half round: {at:?}");
        // it moves on left: right follows
        left_board.show([("character:catpope".to_string(), Some([2.0, 1.2, 0.0]))]);
        left.poll(&mut lc, 300.0);
        carry(&mut lc, &mut right, 300.0);
        right.poll(&mut rc, 300.0);
        assert!(near(right_board.find(&aim).unwrap(), [-2.0, 1.2, 10.0]), "it follows");
        // a known placement overwrites right's manual offset
        right_board.place(Some(Placement { at: [0.0, 0.0, 0.0], yaw: 0.0 }));
        assert!(near(right_board.find(&aim).unwrap(), [2.0, 1.2, 0.0]), "the known placement wins");
        right_board.place(None);
        assert!(near(right_board.find(&aim).unwrap(), [-2.0, 1.2, 10.0]), "without it the offset stands in again");
        // still: nothing new within KEEP_MS, then it goes again, so it is not taken as gone
        left.poll(&mut lc, 400.0);
        assert!(sent(&mut lc, "c-left").is_empty(), "a still target is not sent again at once");
        left.poll(&mut lc, 300.0 + KEEP_MS);
        assert_eq!(sent(&mut lc, "c-left").len(), 1, "but every KEEP_MS");
        // left stops showing it
        left_board.show([("character:catpope".to_string(), None)]);
        left.poll(&mut lc, 1400.0);
        carry(&mut lc, &mut right, 1400.0);
        right.poll(&mut rc, 1400.0);
        assert!(right_board.find(&aim).unwrap_err().contains("deck left does not show character:catpope now"));
        // nothing arrives any more
        right.poll(&mut rc, 1400.0 + QUIET_MS + 1.0);
        assert!(right_board.find(&aim).unwrap_err().contains("sends no position"));
        // the relay goes down
        let mut down = Client::new(Options::new("ws://h:7700/live/CATH", Role::Musician, Some(DECKS))).unwrap();
        right.poll(&mut down, 5000.0);
        assert!(right_board.find(&aim).unwrap_err().contains("the relay is down"));
    }

    #[test]
    fn a_manual_offset_is_read_from_deck_toml() {
        assert_eq!(offset_of("name = \"left\"\n").unwrap(), None);
        assert_eq!(offset_of("name = \"left\"\noffset = { at = [1.0, 0.0, -2.5], yaw = 90 }\n").unwrap(), Some(Placement { at: [1.0, 0.0, -2.5], yaw: 90.0 }));
        assert_eq!(offset_of("[offset]\nat = [0, 0, 4]\n").unwrap(), Some(Placement { at: [0.0, 0.0, 4.0], yaw: 0.0 }), "a table, no turn");
        assert!(offset_of("offset = { at = [1, 2] }\n").unwrap_err().contains("manual offset"));
    }

    /// what the asking deck no longer points at is no longer asked; an ask not renewed lapses
    #[test]
    fn asks_follow_the_camera_and_lapse() {
        let board = Arc::new(Board::default());
        let mut c = joined("c1");
        let mut poses = Poses::new(board.clone());
        board.ask(&["deck:left > spot:altar".into()]);
        assert!(poses.poll(&mut c, 0.0), "a new ask");
        assert_eq!(poses.addresses(), ["/deck:left > spot:altar"]);
        assert!(!poses.poll(&mut c, 50.0), "the same ask");
        board.ask(&[]);
        assert!(poses.poll(&mut c, 100.0) && poses.addresses().is_empty());
        poses.listen(Some("right"), "c9", &["/deck:right > item:incense_burner".into(), "/deck:left > spot:altar".into()], 0.0);
        assert_eq!(board.asked(), ["item:incense_burner"]);
        poses.poll(&mut c, crate::far::LAPSE_MS + 1.0);
        assert!(board.asked().is_empty(), "c9 never asked again");
    }
}
