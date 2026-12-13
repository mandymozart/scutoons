// GENERATED from deck/protocol/schema.json by deck/protocol/generate.ts – edit the schema, run `npm run generate -w shared/live`.
// agents/research/LIVE.md B.6. One envelope per message, JSON over one WebSocket per client. The generator (deck/protocol/generate.ts) reads only the subset used here: object / string / integer / number / boolean / array / $ref / enum / const / oneOf discriminated by `kind` / anyOf of string alternatives (a pattern that starts an address prefix is TypeScript's template literal type) / additionalProperties maps. Edit this file, run `npm run generate -w shared/live`, commit both outputs.
#![allow(clippy::all)]
use serde::{Deserialize, Serialize};

/// A payload whose shape is not fixed yet: any JSON object.
pub type Loose = serde_json::Map<String, serde_json::Value>;

/// LIVE.md B.2. `uplink` is the local relay connected to the hosted one (B.6 Uplink). `reader` (#90, SHOW.md §7) is a phone reading the chapter: all it sends is its `story` events, to the conductor (#527: only while it drives, `reader.drive`). `seat` (#90, SHOW.md §4) is a child conductor's relay in its parent's session, its group is the seat's id. `handheld` (#469, research/HANDHELD-CAMERA.md) is a phone as a handheld camera: it joins with the token the API hands it for one pairing code, all it sends is its `hand.*` messages, to the conductor (the storyboard editor; #1214 its `hand.motion` to the decks too), and it hears `hand.view`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
	#[serde(rename = "conductor")]
	Conductor,
	#[serde(rename = "output")]
	Output,
	#[serde(rename = "bridge")]
	Bridge,
	#[serde(rename = "performer")]
	Performer,
	#[serde(rename = "musician")]
	Musician,
	#[serde(rename = "audience")]
	Audience,
	#[serde(rename = "uplink")]
	Uplink,
	#[serde(rename = "reader")]
	Reader,
	#[serde(rename = "seat")]
	Seat,
	#[serde(rename = "handheld")]
	Handheld,
}

impl Role {
	pub const fn as_str(self) -> &'static str {
		match self {
			Role::Conductor => "conductor",
			Role::Output => "output",
			Role::Bridge => "bridge",
			Role::Performer => "performer",
			Role::Musician => "musician",
			Role::Audience => "audience",
			Role::Uplink => "uplink",
			Role::Reader => "reader",
			Role::Seat => "seat",
			Role::Handheld => "handheld",
		}
	}
}

/// Who a message reaches. Every field narrows; all missing = everyone the sender may reach.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct To {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub role: Option<Role>,
	/// a group id (B.5.3)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub group: Option<String>,
	/// one client id (assigned in `welcome`)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub client: Option<String>,
}

/// B.6: `{ v: 1, seq, at?, from, to?, kind, p }`. `seq` is per session, assigned by the relay; `at` = relay time (ms) when the effect should happen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
	pub v: i64,
	/// 0 before the relay stamped it (client → relay)
	pub seq: u64,
	/// relay time in ms when the effect should happen
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub at: Option<i64>,
	/// client id; `relay` for the relay's own messages
	pub from: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub to: Option<To>,
	#[serde(flatten)]
	pub message: Message,
}

/// `kind` + its payload `p`. One entry per B.6 message; a loose payload (`Loose`) marks a kind whose shape is not fixed yet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "p")]
pub enum Message {
	#[serde(rename = "hello")]
	Hello(Hello),
	#[serde(rename = "welcome")]
	Welcome(Welcome),
	#[serde(rename = "ping")]
	Ping(Ping),
	#[serde(rename = "pong")]
	Pong(Pong),
	#[serde(rename = "state")]
	State(State),
	#[serde(rename = "cue")]
	Cue(Cue),
	#[serde(rename = "vote.open")]
	VoteOpen(VoteOpen),
	#[serde(rename = "vote.close")]
	VoteClose(VoteClose),
	#[serde(rename = "vote.hold")]
	VoteHold(VoteHold),
	#[serde(rename = "vote.cast")]
	VoteCast(VoteCast),
	#[serde(rename = "vote.tally")]
	VoteTally(VoteTally),
	#[serde(rename = "vote.result")]
	VoteResult(VoteResult),
	#[serde(rename = "assign")]
	Assign(Assign),
	#[serde(rename = "panic")]
	Panic(Panic),
	#[serde(rename = "media.preload")]
	MediaPreload(MediaPreload),
	#[serde(rename = "media.ready")]
	MediaReady(MediaReady),
	#[serde(rename = "snapshot")]
	Snapshot(Snapshot),
	#[serde(rename = "cell")]
	Cell(CellChange),
	#[serde(rename = "say")]
	Say(Loose),
	#[serde(rename = "line")]
	Line(Loose),
	#[serde(rename = "fx")]
	Fx(Loose),
	#[serde(rename = "colour")]
	Colour(Loose),
	#[serde(rename = "story")]
	Story(Loose),
	#[serde(rename = "presence")]
	Presence(Presence),
	#[serde(rename = "ready")]
	Ready(Empty),
	#[serde(rename = "pickup")]
	Pickup(Pickup),
	#[serde(rename = "react")]
	React(React),
	#[serde(rename = "device")]
	Device(Device),
	#[serde(rename = "device.in")]
	DeviceIn(DeviceIn),
	#[serde(rename = "devices")]
	Devices(Devices),
	#[serde(rename = "deck.graph")]
	DeckGraph(DeckGraph),
	#[serde(rename = "deck.values")]
	DeckValues(DeckValues),
	#[serde(rename = "deck.midi")]
	DeckMidi(DeckMidi),
	#[serde(rename = "deck.listen")]
	DeckListen(DeckListen),
	#[serde(rename = "deck.events")]
	DeckEvents(DeckEvents),
	#[serde(rename = "deck.draft")]
	DeckDraft(DeckDraft),
	#[serde(rename = "deck.draft.query")]
	DeckDraftQuery(DeckDraftQuery),
	#[serde(rename = "deck.draft.sources")]
	DeckDraftSources(DeckDraftSources),
	#[serde(rename = "deck.story")]
	DeckStory(Empty),
	#[serde(rename = "reader.drive")]
	ReaderDrive(ReaderDrive),
	#[serde(rename = "scene.sync")]
	SceneSync(SceneSync),
	#[serde(rename = "deck.synced")]
	DeckSynced(DeckSynced),
	#[serde(rename = "deck.quality")]
	DeckQuality(DeckQuality),
	#[serde(rename = "tempo")]
	Tempo(Tempo),
	#[serde(rename = "kick")]
	Kick(Kick),
	#[serde(rename = "rename")]
	Rename(Rename),
	#[serde(rename = "roles")]
	Roles(Roles),
	#[serde(rename = "seat")]
	Seat(SeatWord),
	#[serde(rename = "seat.state")]
	SeatState(SeatState),
	#[serde(rename = "flash")]
	Flash(Flash),
	#[serde(rename = "flash.report")]
	FlashReport(FlashReport),
	#[serde(rename = "address")]
	Address(Address),
	#[serde(rename = "address.answer")]
	AddressAnswer(AddressAnswer),
	#[serde(rename = "hand.pose")]
	HandPose(HandPose),
	#[serde(rename = "hand.motion")]
	HandMotion(HandMotion),
	#[serde(rename = "hand.state")]
	HandState(HandState),
	#[serde(rename = "hand.record")]
	HandRecord(HandRecord),
	#[serde(rename = "hand.recenter")]
	HandRecenter(Empty),
	#[serde(rename = "hand.view")]
	HandView(HandView),
	#[serde(rename = "cameras")]
	Cameras(Cameras),
	#[serde(rename = "camera.claim")]
	CameraClaim(CameraClaim),
	#[serde(rename = "camera.leave")]
	CameraLeave(CameraLeave),
	#[serde(rename = "camera.force")]
	CameraForce(CameraForce),
	#[serde(rename = "camera.flash")]
	CameraFlash(CameraFlash),
	#[serde(rename = "error")]
	Error(Error),
}

impl Message {
	/// The `kind` string on the wire.
	pub fn kind(&self) -> &'static str {
		match self {
			Message::Hello(_) => "hello",
			Message::Welcome(_) => "welcome",
			Message::Ping(_) => "ping",
			Message::Pong(_) => "pong",
			Message::State(_) => "state",
			Message::Cue(_) => "cue",
			Message::VoteOpen(_) => "vote.open",
			Message::VoteClose(_) => "vote.close",
			Message::VoteHold(_) => "vote.hold",
			Message::VoteCast(_) => "vote.cast",
			Message::VoteTally(_) => "vote.tally",
			Message::VoteResult(_) => "vote.result",
			Message::Assign(_) => "assign",
			Message::Panic(_) => "panic",
			Message::MediaPreload(_) => "media.preload",
			Message::MediaReady(_) => "media.ready",
			Message::Snapshot(_) => "snapshot",
			Message::Cell(_) => "cell",
			Message::Say(_) => "say",
			Message::Line(_) => "line",
			Message::Fx(_) => "fx",
			Message::Colour(_) => "colour",
			Message::Story(_) => "story",
			Message::Presence(_) => "presence",
			Message::Ready(_) => "ready",
			Message::Pickup(_) => "pickup",
			Message::React(_) => "react",
			Message::Device(_) => "device",
			Message::DeviceIn(_) => "device.in",
			Message::Devices(_) => "devices",
			Message::DeckGraph(_) => "deck.graph",
			Message::DeckValues(_) => "deck.values",
			Message::DeckMidi(_) => "deck.midi",
			Message::DeckListen(_) => "deck.listen",
			Message::DeckEvents(_) => "deck.events",
			Message::DeckDraft(_) => "deck.draft",
			Message::DeckDraftQuery(_) => "deck.draft.query",
			Message::DeckDraftSources(_) => "deck.draft.sources",
			Message::DeckStory(_) => "deck.story",
			Message::ReaderDrive(_) => "reader.drive",
			Message::SceneSync(_) => "scene.sync",
			Message::DeckSynced(_) => "deck.synced",
			Message::DeckQuality(_) => "deck.quality",
			Message::Tempo(_) => "tempo",
			Message::Kick(_) => "kick",
			Message::Rename(_) => "rename",
			Message::Roles(_) => "roles",
			Message::Seat(_) => "seat",
			Message::SeatState(_) => "seat.state",
			Message::Flash(_) => "flash",
			Message::FlashReport(_) => "flash.report",
			Message::Address(_) => "address",
			Message::AddressAnswer(_) => "address.answer",
			Message::HandPose(_) => "hand.pose",
			Message::HandMotion(_) => "hand.motion",
			Message::HandState(_) => "hand.state",
			Message::HandRecord(_) => "hand.record",
			Message::HandRecenter(_) => "hand.recenter",
			Message::HandView(_) => "hand.view",
			Message::Cameras(_) => "cameras",
			Message::CameraClaim(_) => "camera.claim",
			Message::CameraLeave(_) => "camera.leave",
			Message::CameraForce(_) => "camera.force",
			Message::CameraFlash(_) => "camera.flash",
			Message::Error(_) => "error",
		}
	}
}

/// B.11 (3): majority = most votes; groups = each group's majority is one vote; first = the first option to reach `n`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VoteRule {
	#[serde(rename = "majority")]
	Majority,
	#[serde(rename = "groups")]
	Groups,
	#[serde(rename = "first")]
	First,
}

impl VoteRule {
	pub const fn as_str(self) -> &'static str {
		match self {
			VoteRule::Majority => "majority",
			VoteRule::Groups => "groups",
			VoteRule::First => "first",
		}
	}
}

/// conductor → relay → the voting groups. `options` are the choice event's labels (index = option). The relay tallies, closes at `seconds` by itself and sends `vote.result`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteOpen {
	pub vote: String,
	pub options: Vec<String>,
	pub rule: VoteRule,
	/// rule first: the votes an option needs
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub n: Option<i64>,
	pub seconds: i64,
	/// the option when nobody voted (default 0)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub fallback: Option<i64>,
	/// which groups vote (default: all audience)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub groups: Option<Vec<String>>,
	/// #547: the cell's filter – the voters are every client in a role (decks too) in `groups` that passes it (the relay tests it with the facts it holds: account and approved only from the proof); only they hear the vote, are counted and may cast. None: the audience (in `groups`: also performers and musicians)
	#[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
	pub r#where: Option<Filter>,
	/// a voter sees the tally once they have voted (never before)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub show: Option<bool>,
	/// the choice event's question by locale (a phone shows its device's language, else the first); texts are locale maps
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub question: Option<std::collections::HashMap<String, String>>,
	/// `options` by locale, same order; `options` is the default
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub labels: Option<std::collections::HashMap<String, Vec<String>>>,
	/// #552: a story question's choice – the relay copies it onto `vote.result` for the linked reader; none: a typed question
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub story: Option<VoteStory>,
}

/// conductor → relay: close now; `override` = the conductor's option instead of the rule's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteClose {
	pub vote: String,
	#[serde(rename = "override", default, skip_serializing_if = "Option::is_none")]
	pub r#override: Option<i64>,
}

/// conductor → relay: hold the vote – the countdown stops where it is, votes are still accepted; `hold: false` runs it on. The tally says `paused`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteHold {
	pub vote: String,
	pub hold: bool,
}

/// relay → conductor every 250 ms while a vote is open (→ the audience too when the vote shows it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteTally {
	pub vote: String,
	pub counts: Vec<i64>,
	pub voters: i64,
	/// ms until the vote closes by itself (stands still while held)
	pub left: i64,
	/// the conductor holds the countdown
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub paused: Option<bool>,
	/// the counts per group (conductor only)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub groups: Option<std::collections::HashMap<String, Vec<i64>>>,
	/// the connected voting devices; the vote closes when all have voted
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub expected: Option<i64>,
}

/// `tie` (#558): the rule's most votes were shared – protocol vote.rs `winner` broke it (the fallback when it is tied, else the first tied option). A client that does not know a value words it as `rule`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum VoteHow {
	#[serde(rename = "rule")]
	Rule,
	#[serde(rename = "fallback")]
	Fallback,
	#[serde(rename = "override")]
	Override,
	#[serde(rename = "tie")]
	Tie,
}

impl VoteHow {
	pub const fn as_str(self) -> &'static str {
		match self {
			VoteHow::Rule => "rule",
			VoteHow::Fallback => "fallback",
			VoteHow::Override => "override",
			VoteHow::Tie => "tie",
		}
	}
}

/// relay → everyone: the option the conductor applies as the choice event (B.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteResult {
	pub vote: String,
	pub option: i64,
	pub counts: Vec<i64>,
	pub how: VoteHow,
	/// the counts per group
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub groups: Option<std::collections::HashMap<String, Vec<i64>>>,
	/// #552: the open vote's `story`, as it was opened – the linked reader picks `options[option]` if it stands at `event` (deck-space linked.rs `Place`)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub story: Option<VoteStory>,
}

/// #552 (SHOW.md §15 3): the story's choice a vote asks – the `showChoices` event's id and each option's `addChoice` id in the vote's option order ('' = that option has none: no reader can be at it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteStory {
	pub event: String,
	pub options: Vec<String>,
}

/// conductor → relay → the outlet's clients on a row change: the outlet's new cell (B.5.2 `Cell`, resolved by the conductor – a deck renders it natively, #186).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CellChange {
	pub outlet: String,
	pub cell: Cell,
}

/// What a client shows when it joins / reconnects / is moved (B.6): the last state, the current cell per outlet it sees, the open vote, the last instruction (say) per group it sees. The conductor sees every outlet and group.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Snapshot {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub state: Option<State>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub cells: Option<std::collections::HashMap<String, Cell>>,
	/// the last `media.preload` per outlet it sees – a reconnecting output resolves its cell's media ids with it
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub media: Option<std::collections::HashMap<String, MediaPreload>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub vote: Option<VoteOpen>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub say: Option<std::collections::HashMap<String, Loose>>,
	/// #188: every deck's being by client id (the conductor's snapshot)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub decks: Option<std::collections::HashMap<String, DeckState>>,
	/// #195: the last `scene.sync`, if it is addressed to this client (a deck joining later syncs too; the conductor always sees it)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub sync: Option<SceneSync>,
	/// #195: each deck's last `deck.synced` for that sync, by client id (the conductor's snapshot)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub synced: Option<std::collections::HashMap<String, DeckSynced>>,
	/// #321: the show clock's last anchor (every client but a bridge)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub tempo: Option<Tempo>,
	/// #90: the parent's last word to this subtree (a conductor), or to this seat (a child relay)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub seat: Option<SeatWord>,
	/// #90: each seat's readout (the conductor's snapshot)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub seats: Option<std::collections::HashMap<String, SeatState>>,
	/// #90: the last flash
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub flash: Option<Flash>,
	/// #471: each deck's and sub conductor's last flash.report, by its path (the conductor's snapshot): the flash list of a conductor that joins later
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub reports: Option<std::collections::HashMap<String, FlashReport>>,
	/// #527: the reader who drives the session's story (`reader.drive`) – a reader's snapshot (also on a resume) and the conductor's; missing: nobody
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub driver: Option<String>,
	/// the session's seq when the snapshot was taken
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub seq: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Empty {}

/// client → relay, the first message. Audience / performer / musician / output join with the session code (+ group from their QR); conductor and bridge with a session token.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hello {
	pub code: String,
	pub role: Role,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub group: Option<String>,
	/// trimmed to 24 characters by the relay
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub nick: Option<String>,
	/// #478: what the client is – native, browser, phone … (the words of a flash report's `device`); a role's filter may ask it
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub device: Option<String>,
	/// HMAC session token (conductor, bridge, uplink)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub token: Option<String>,
	/// #478: the API's signed facts of this client for this session (`GET /api/live/proof`: account roles, an approved deck) – a role's filter may ask them; none, a bad or an expired one: a guest
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub proof: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub resume: Option<Resume>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Resume {
	pub client: String,
	pub seq: i64,
	/// the `key` of this client's `welcome`: the proof that it is the client it names
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub key: Option<String>,
}

/// relay → client after `hello`: the snapshot of what this client should show now (B.6). On a `resume` inside the replay buffer the snapshot is empty and the missed messages follow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Welcome {
	pub client: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub group: Option<String>,
	pub snapshot: Snapshot,
	/// relay time, ms
	pub now: i64,
	/// this client's secret for a later `resume`; no other client ever sees it
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub key: Option<String>,
}

/// client → relay. `t0`: the client's own clock when it sent the ping, in a unit of its choosing (the relay only echoes it; a deck sends µs – #321, the show clock's offset filter).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ping {
	pub t0: i64,
}

/// relay → the client: its `t0` back and the relay's time (ms) when the ping arrived – a sample of the relay's clock against the client's (deck-core `tempo::sync`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pong {
	pub t0: i64,
	pub t1: i64,
}

/// #321 (plan §3.7): the show clock's anchor – at relay ms `at` the show was at `beat`, running at `bpm` (or stopped: the beat stands), `per_bar` beats a bar. The leading deck (its picker, its scene's `lead`, or a deck on MIDI clock in – the venue's table-top clock) sends it only when its tempo line changed; the relay fills a missing `at` with now + the lead, keeps the last one for the snapshot and routes it to everyone else. The conductor may always lead; a deck leads while no other connected client does. Every deck on the show clock maps the anchor through its offset filter and follows the line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tempo {
	pub bpm: f64,
	pub per_bar: u64,
	pub beat: f64,
	pub running: bool,
	/// relay ms; the envelope's `at` when missing
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub at: Option<i64>,
	/// #90: the clock domain, a sub conductor's own time; missing = "show", the top conductor's clock. A domain stays inside its subtree: each subtree is a session of its own and a parent's anchor only reaches the child's conductor, which takes it or keeps its own
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub domain: Option<String>,
}

/// conductor → relay on every change; folded into the snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
	pub row: i64,
	pub slice: i64,
	pub vars: std::collections::HashMap<String, f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub inventory: Option<Vec<String>>,
}

/// conductor → relay; the relay splits `actions` per outlet → `to`. Actions are loose until the show schema (B.5) lands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cue {
	pub id: String,
	pub actions: Vec<Loose>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoteCast {
	pub vote: String,
	pub option: i64,
}

/// B.6: conductor → relay → that client: it moves to `group` and gets its new snapshot. #478: a group is a role; "" = no role (the client stays in the session, on the idle scene). `lock` (the conductor only) holds it there, a lock from above (the cascade of 2026-11-02); any other assign frees it. A deck sends its own assign (`client` itself, no `lock`) to take a role it may take, or none, at any time – unless it is locked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assign {
	pub client: String,
	pub group: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub lock: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Panic {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub black: Option<bool>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub stop: Option<bool>,
}

/// conductor → relay → the outlet's clients before doors (LIVE.md B.5.6, #186): fetch and cache these, then answer `media.ready`. The relay keeps the last one per outlet for the snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaPreload {
	pub outlet: String,
	pub items: Vec<MediaItem>,
}

/// #193: a set's spot carries rendered variants – a still, a rendered video, a 3D model; the Live view picks one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpotMode {
	#[serde(rename = "still")]
	Still,
	#[serde(rename = "video")]
	Video,
	#[serde(rename = "model3d")]
	Model3d,
}

impl SpotMode {
	pub const fn as_str(self) -> &'static str {
		match self {
			SpotMode::Still => "still",
			SpotMode::Video => "video",
			SpotMode::Model3d => "model3d",
		}
	}
}

/// One medium of a preload: `id` (what layers name as `media`) and either a `url` (show media under live/<toon>/ on the CDN, fetched with the deck token) or a set reference `set` + `spot` + `mode` (#193 – the deck resolves it: the API by id once the set model exists, today a local path / URL fallback).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaItem {
	pub id: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub url: Option<String>,
	/// a set id (#193: one staging of a place, e.g. `cathedral`)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub set: Option<String>,
	/// a named spot of the set (missing = the set's default view)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub spot: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub mode: Option<SpotMode>,
	/// the size, if known
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub bytes: Option<u64>,
}

/// an outlet's client → relay → conductor: what of the outlet's preload is cached (`ready`) and what is not (`missing`, the reason per id in `why`) – the conductor's ready light. Sent after each preload and again while it retries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaReady {
	pub outlet: String,
	pub ready: Vec<String>,
	pub missing: Vec<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub why: Option<std::collections::HashMap<String, String>>,
}

/// B.5.2: own = the cell's layers; mirror = what outlet `of` shows; black = black (a device outlet: all off).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CellMode {
	#[serde(rename = "own")]
	Own,
	#[serde(rename = "mirror")]
	Mirror,
	#[serde(rename = "black")]
	Black,
}

impl CellMode {
	pub const fn as_str(self) -> &'static str {
		match self {
			CellMode::Own => "own",
			CellMode::Mirror => "mirror",
			CellMode::Black => "black",
		}
	}
}

/// B.5.2 `Cell` on the wire: what one outlet shows for the current row, resolved by the conductor (toon picks as toon + chapter + slice index, live media by preload id, sets by set + spot + mode). `layers` back → front.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cell {
	pub mode: CellMode,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub layers: Option<Vec<Layer>>,
	/// mirror: the outlet whose cell this one shows
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub of: Option<String>,
	/// a device outlet: the messages on row enter
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub send: Option<Vec<DeviceMsg>>,
}

/// B.5.2 `Layer`: a source in a box of the outlet. `enter` / `exit` fade it in / out when the cell changes (missing = the outlet's default crossfade); a layer with the same id and source in both cells stays.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Layer {
	pub id: String,
	pub src: LayerSrc,
	#[serde(rename = "box", default, skip_serializing_if = "Option::is_none")]
	pub r#box: Option<LayerBox>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub fit: Option<Fit>,
	/// 0–1 (default 1)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub opacity: Option<f64>,
	#[serde(rename = "loop", default, skip_serializing_if = "Option::is_none")]
	pub r#loop: Option<bool>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub enter: Option<Transition>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub exit: Option<Transition>,
}

/// A box in % of the outlet (a panel's crop: of the slice); x, y = the top left corner. A layer without one fills the outlet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerBox {
	pub x: f64,
	pub y: f64,
	pub w: f64,
	pub h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Fit {
	#[serde(rename = "cover")]
	Cover,
	#[serde(rename = "contain")]
	Contain,
}

impl Fit {
	pub const fn as_str(self) -> &'static str {
		match self {
			Fit::Cover => "cover",
			Fit::Contain => "contain",
		}
	}
}

/// A layer's fade when the cell changes, `ms` long (0 = a cut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transition {
	pub ms: u64,
}

/// What a layer shows (B.5.2 ToonSrc / LiveSrc, resolved). From the toon (the public library): scroll, slice, panel, surtitles. Live: video / image / model3d (a preloaded medium by id), set (a set's spot in a mode, #193), text, colour, camera. A show's cell: piece (#89).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "p")]
pub enum LayerSrc {
	#[serde(rename = "scroll")]
	Scroll(ToonChapter),
	#[serde(rename = "slice")]
	Slice(ToonSlice),
	#[serde(rename = "panel")]
	Panel(ToonPanel),
	#[serde(rename = "surtitles")]
	Surtitles(Surtitles),
	#[serde(rename = "video")]
	Video(MediaSrc),
	#[serde(rename = "image")]
	Image(MediaSrc),
	#[serde(rename = "model3d")]
	Model3d(MediaSrc),
	#[serde(rename = "set")]
	Set(SetSrc),
	#[serde(rename = "text")]
	Text(TextSrc),
	#[serde(rename = "colour")]
	Colour(ColourSrc),
	#[serde(rename = "camera")]
	Camera(CameraSrc),
	#[serde(rename = "piece")]
	Piece(PieceSrc),
}

impl LayerSrc {
	/// The `kind` string on the wire.
	pub fn kind(&self) -> &'static str {
		match self {
			LayerSrc::Scroll(_) => "scroll",
			LayerSrc::Slice(_) => "slice",
			LayerSrc::Panel(_) => "panel",
			LayerSrc::Surtitles(_) => "surtitles",
			LayerSrc::Video(_) => "video",
			LayerSrc::Image(_) => "image",
			LayerSrc::Model3d(_) => "model3d",
			LayerSrc::Set(_) => "set",
			LayerSrc::Text(_) => "text",
			LayerSrc::Colour(_) => "colour",
			LayerSrc::Camera(_) => "camera",
			LayerSrc::Piece(_) => "piece",
		}
	}
}

/// SHOW.md §5, a cell is a piece plus values: the piece (a place, `scene:nave`, `rig:storm`, `character:yellowmouse`) and all its values, resolved by the conductor along the path really taken (keep, values). The deck compares: same piece, the values glide; other piece, load and crossfade.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PieceSrc {
	pub piece: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub values: Option<Loose>,
	/// the show's stage background ({ colour } | { image } | { video }), over the piece's own; the deck's core reads it (deck-catalog `Background`)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub background: Option<Loose>,
	/// #1106: a show cell's pick of a story scene, resolved by the conductor – the piece is the pick's scene; the deck's core draws it with this look (deck-space pick_play.rs)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub pick: Option<StoryPick>,
}

/// #1106: how a picked scene is drawn (the storyfront's pick resolved): the look; the scene's lights are its own light objects (#1187)
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoryPick {
	pub look: String,
}

/// scroll: the chapter's slices running one after the other.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToonChapter {
	pub toon: String,
	pub chapter: u64,
}

/// slice: one slice; `slice` = its index in the chapter's reading order (the slices with an image, 0-based – the conductor resolves the show's pick to it).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToonSlice {
	pub toon: String,
	pub chapter: u64,
	pub slice: u64,
}

/// panel: a crop of one slice (`crop` in % of the slice).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToonPanel {
	pub toon: String,
	pub chapter: u64,
	pub slice: u64,
	pub crop: LayerBox,
}

/// surtitles: the dialog of the slice the show is on (`state.slice`, an index like ToonSlice's) in `locale`; `of` = one character's lines only.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Surtitles {
	pub toon: String,
	pub chapter: u64,
	pub locale: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub of: Option<String>,
}

/// a medium of the outlet's preload, by its id
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaSrc {
	pub media: String,
}

/// #193: a set's spot in a mode – a use names set + spot, never a file. still / video = the spot's rendered variant as a picture; model3d = the set as the deck's 3D space, the camera at the spot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetSrc {
	pub set: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub spot: Option<String>,
	pub mode: SpotMode,
}

/// text: a locale map (the deck shows its locale, else the first); `size` = the line height in % of the outlet height (default 6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextSrc {
	pub text: std::collections::HashMap<String, String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub size: Option<f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub colour: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColourSrc {
	/// #rrggbb or #rrggbbaa
	pub colour: String,
}

/// camera: a video input on the output machine, by name (the deck's video-in – not built yet).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraSrc {
	pub input: String,
}

/// B.6: conductor → relay: the client is told (`error` code `kicked`) and its link ends; it joins again only with a new `hello`, which the conductor can answer the same way.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Kick {
	pub client: String,
}

/// B.6: conductor → relay → that client. The relay cleans the nick (24 characters, the blocklist); empty = none. #478: a client renames itself too (`client` itself): its name, the conductor sees `role: name`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rename {
	pub client: String,
	pub nick: String,
}

/// #90, SHOW.md §4b: how a child takes its parent's rows, a child treats its parent like a reader. follow = the row fires, suggest = its operator decides, free = ignored. The local GO always works.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Word {
	#[serde(rename = "follow")]
	Follow,
	#[serde(rename = "suggest")]
	Suggest,
	#[serde(rename = "free")]
	Free,
}

impl Word {
	pub const fn as_str(self) -> &'static str {
		match self {
			Word::Follow => "follow",
			Word::Suggest => "suggest",
			Word::Free => "free",
		}
	}
}

/// #90: what a parent's row says to its seat: `go` to a row of the child's, or `free`, it is left to itself; `none` only carries the word and the lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Says {
	#[serde(rename = "go")]
	Go,
	#[serde(rename = "free")]
	Free,
	#[serde(rename = "none")]
	None,
}

impl Says {
	pub const fn as_str(self) -> &'static str {
		match self {
			Says::Go => "go",
			Says::Free => "free",
			Says::None => "none",
		}
	}
}

/// #90: conductor → its relay → the child relay in that seat (`to`: role seat, group the seat's id) → the child's conductor. The last one per seat is kept: a child conductor that joins later finds it in its snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeatWord {
	pub seat: String,
	pub word: Word,
	pub says: Says,
	/// with `says: go`: the child's row
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub row: Option<String>,
	/// a lock from above: the parent's word wins over the child's own (SHOW.md §4b); only ever sent for a seat that may be locked
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub lock: Option<bool>,
}

/// #90: a child conductor's readout, up to its parent's relay, which keeps it per seat for the parent's presence.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SeatState {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub show: Option<Pinned>,
	/// the row that fired last
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub row: Option<String>,
	/// clients ready in its subtree
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub ready: Option<u64>,
	/// clients connected in its subtree
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub clients: Option<u64>,
	/// the word in force
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub word: Option<Word>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub locked: Option<bool>,
	/// the clock domain it runs on; missing = the parent's
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub clock: Option<String>,
	/// set by the parent's relay: false = the seat's link went away
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub online: Option<bool>,
}

/// #90: a show at an exact version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pinned {
	pub id: String,
	pub version: u64,
}

/// #90, SHOW.md §4b: one assignment, the tree resolved to exact versions. Goes down the tree seat by seat. A lock from above wins, otherwise the nearest wins, a deck may refuse; every deck reports what it runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Flash {
	pub root: Pinned,
	/// the root first, each show once
	pub shows: Vec<Pinned>,
	/// a lock from above
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub lock: Option<bool>,
	/// how many conductors it came through; 0 = from this conductor's own operator
	pub hops: u64,
	/// #91: the show of the conductor whose session it is in now, at the version the flash pins; a deck takes its outlet's cells of that one
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub here: Option<Pinned>,
	/// #471: this flash's identity; a deck takes one flash once (a rejoin hands it the same one again)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub id: Option<String>,
	/// #471: who flashed, for the deck's notice
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub by: Option<String>,
	/// #471: the paths the operator left out, relative to the session it is in now (a client id; `<show>/…` for a sub conductor's session, the show its seat sits). A deck not named here takes it, also one that joins later
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub skip: Option<Vec<String>>,
	/// #475: what each outlet of `here` plays – the pieces its cells name, each once, by outlet. A deck checks them without reading the show document; an outlet that is not listed gets no cell. Absent: the conductor does not hold that version yet, a deck reads the show itself
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub needs: Option<std::collections::HashMap<String, Vec<FlashNeed>>>,
	/// #471: the paths the prompt warned of and the operator accepted (asked not to be flashed, unsaved configuration): flashed anyway
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub force: Option<Vec<String>>,
}

/// #475: one piece an outlet's cells name, and the first row that names it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlashNeed {
	pub piece: String,
	pub row: String,
}

/// #90: what a deck or conductor runs after a flash, to its conductor and on up. `from` of the envelope is the path it came along.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FlashReport {
	pub running: Pinned,
	pub accepted: bool,
	/// why it refused
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub why: Option<String>,
	/// #91: a deck's outlet (none: a conductor)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub outlet: Option<String>,
	/// #91: a deck has everything its outlet's cells name (the show and each piece); never blocks GO
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub ready: Option<bool>,
	/// #91: what it lacks, in words (deck-show's), one line each
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub lacks: Option<Vec<String>>,
	/// #471: the deck asks not to be flashed, and why (a request, not a lock)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub keep: Option<String>,
	/// #471: the deck has configuration a flash would replace
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub unsaved: Option<bool>,
	/// #471: how many local mappings the deck has (they stay through a flash)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub mappings: Option<u64>,
	/// #471: native, browser, phone … (the flash list's filter)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub device: Option<String>,
	/// #471: the deck's own version, kept when a flash replaced it
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub kept: Option<Pinned>,
	/// #471: the deck runs its own kept version, not the flashed one
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub own: Option<bool>,
}

/// #90, #546 (SHOW.md §9, §15 2): who a row's address reaches and who a show cell's column gets (a vote's: the relay tests it). Every fact it names must hold; `account` admits any one of its values (`guest`: anyone with the code); a missing fact fails. No filter: everyone. The one rule: protocol `filter::passes`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Filter {
	/// the group a client joined with (its QR's, a deck's outlet)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub group: Option<String>,
	/// browser, native, phone … (the words of a flash report's `device`)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub device: Option<String>,
	/// its account facts, only from the server's proof (`hello.proof`)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub account: Option<Vec<Account>>,
	/// an approved (paired) deck, only from the server's proof
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub approved: Option<bool>,
}

/// #478 (owner 2026-11-10 [role]): what a person is to the server – `guest` not signed in (only the code), `member`, `creator`, `admin`, `live` (the in-house manager, an account role only used in live use)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Account {
	#[serde(rename = "guest")]
	Guest,
	#[serde(rename = "member")]
	Member,
	#[serde(rename = "creator")]
	Creator,
	#[serde(rename = "admin")]
	Admin,
	#[serde(rename = "live")]
	Live,
}

impl Account {
	pub const fn as_str(self) -> &'static str {
		match self {
			Account::Guest => "guest",
			Account::Member => "member",
			Account::Creator => "creator",
			Account::Admin => "admin",
			Account::Live => "live",
		}
	}
}

/// #478, SHOW.md §9: who may take a role. Any one fact admits; a role without a filter admits a guest, so anyone with the code. The relay tests it (`device` as the client says it in its `hello`, `group` as it joined); an account fact and `approved` admit only with the server's proof in the client's `hello.proof`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Admits {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub account: Option<Vec<Account>>,
	/// an approved (paired) deck
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub approved: Option<bool>,
	/// browser, native, phone … (the words of a flash report's `device`)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub device: Option<Vec<String>>,
	/// the group a client joined with (its QR's, a deck's outlet)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub group: Option<Vec<String>>,
}

/// #478: a role the conductor gives out – a stage outlet of its show, the group a client sits in. `for`: who may take it (none: anyone with the code); only the conductor sees it. `here`: how many are in it (the relay's count).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShowRole {
	pub id: String,
	/// its name for people (none: the id)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub label: Option<String>,
	#[serde(rename = "for", default, skip_serializing_if = "Option::is_none")]
	pub r#for: Option<Admits>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub here: Option<u64>,
}

/// #478: conductor → relay: the roles of its show (the relay keeps them for the session); relay → client: the roles it may take, with how many are in each – when it joins and whenever that changes (the conductor gets every one).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Roles {
	pub roles: Vec<ShowRole>,
	/// relay → a deck or phone: whether a conductor is in the session now (a rejoining deck whose conductor is gone waits); missing from a conductor
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub conductor: Option<bool>,
}

/// #478: one client as presence tells the conductor: its role (group; none = no role), its name, its device, its proven account fact, a lock from above.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Present {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub group: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub nick: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub device: Option<String>,
	/// the strongest account fact its proof shows (none: guest)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub account: Option<Account>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub locked: Option<bool>,
}

/// #90, SHOW.md §8: `kind:id > action`, down the tree. Whoever plays it picks up; finding nobody stays silent and is logged, it never goes up to a wider address.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Address {
	/// the sender's, the answers carry it
	pub id: String,
	pub address: String,
	pub action: String,
	#[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
	pub r#where: Option<Filter>,
	/// #621: the show clock's beat it plays on (a show cell's camera cut on its row's bar or phrase); none = at once
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub beat: Option<f64>,
}

/// #90: one receiver's count, up to the conductor that asked: it picked up (`reached`), passed the filter (`passed`), a handler took it (`answered`). A receiver the address does not name sends nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddressAnswer {
	pub id: String,
	pub reached: u64,
	pub passed: u64,
	pub answered: u64,
}

/// relay → conductor: clients per group, who is ready; the decks that stream a being (#188 – a deck that left is gone from `decks`) and who sends values to whom (`routes`); each client's link (`links`, #223 – sent again when a client's rate changes); each deck's render quality (`quality`, #220 – sent again when a deck reports a change).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Presence {
	pub groups: std::collections::HashMap<String, i64>,
	pub ready: Vec<String>,
	/// client ids with a `deck.graph`, sorted
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub decks: Option<Vec<String>>,
	/// every sender → receiver pair `deck.values` went along, sorted
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub routes: Option<Vec<Route>>,
	/// #223: each client's link as the relay measures it, by client id (audience phones left out)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub links: Option<std::collections::HashMap<String, LinkQuality>>,
	/// #220: each deck's last `deck.quality`, by client id (a client that left is gone)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub quality: Option<std::collections::HashMap<String, DeckQuality>>,
	/// #90: each seat's readout, by seat id
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub seats: Option<std::collections::HashMap<String, SeatState>>,
	/// #90: this relay's link to its parent; missing = it has none
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub parent: Option<bool>,
	/// #478: who sits where under which name, by client id – every deck, and a phone in a role
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub who: Option<std::collections::HashMap<String, Present>>,
	/// #527: every linked reader in the session (its name, its device), by client id
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub readers: Option<std::collections::HashMap<String, Present>>,
	/// #527: the reader who drives the session's story (`reader.drive`); missing: nobody
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub driver: Option<String>,
}

/// #223: one client's link: the smoothed WebSocket ping round trip, the rate the relay sends it state-like messages at (`deck.values`, `presence`, `vote.tally`, `state` – 30 = as fast as they come, down to 5 on a link that can't carry more), and how many of them it replaced before they went out (a stalled client gets the newest, not a backlog).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinkQuality {
	/// ms; missing before the first pong
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub rtt: Option<u64>,
	pub hz: u64,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub skipped: Option<u64>,
}

/// #188: a deck's values flow from client `from` to client `to` (the conductor's scene draws a hose between their beings).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Route {
	pub from: String,
	pub to: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckNode {
	pub id: String,
	/// a deck-native node kind (`fm`, `lfo`, `space` …)
	pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckLink {
	/// `node.port` (an output)
	pub from: String,
	/// `node.port` (an input)
	pub to: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub scale: Option<f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub offset: Option<f64>,
}

/// #188 phase 4: a deck → relay → the conductor, on joining and when its scene changes: its being – the stage graph's nodes and links (the body), the head's character, the body's size (m), the moods calm → wild, the exposed parameters. The relay keeps the last one per client for the conductor's snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckGraph {
	pub nodes: Vec<DeckNode>,
	pub links: Vec<DeckLink>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub character: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub size: Option<f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub moods: Option<Vec<String>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub expose: Option<Vec<String>>,
}

/// #188 phase 4 (the stream #189's sends build on): a deck → relay → the conductor (and `to`, if set), only what changed, at most 30 / s (the relay drops the rest). `values`: a path – `node.port` (a control input, a control output, an audio output's block peak) or `node.shape` (an LFO's waveform) – → a float vector (1 … n components; one today). `mood`: the head's mood when it changed. Not kept for replay: the relay folds them into the snapshot's `decks`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckValues {
	pub values: std::collections::HashMap<String, Vec<f64>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub mood: Option<String>,
}

/// #211: a deck → relay → the conductor (and `to`, if set): MIDI its parameters send as outputs (a mapping's target `port = "conductor"` – CC / note / pitch bend, status byte first), for the conductor to route on like device input. Only decks send it; not kept for replay (a value stream, not state).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckMidi {
	pub msgs: Vec<MidiBytes>,
}

/// #469: a handheld → relay → the conductor: the phone's own pose in its world (the editor maps it onto the shot camera). `t` = the phone's clock (ms), `p` = position (metres, 3 numbers), `q` = rotation (quaternion x y z w, 4 numbers). Latest wins: on QUIC a datagram; a pose not newer than the last one from that phone is dropped (by the relay and by the receiving client); never logged or replayed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandPose {
	pub t: f64,
	pub p: Vec<f64>,
	pub q: Vec<f64>,
}

/// #1214: a handheld → relay → the session's decks and conductor: the phone's motion sensor. `t` = the phone's clock (ms); `status` its state; `v` = while `live` the motion channels (accel x y z in m/s² with gravity, rotation rate x y z in rad/s, orientation quaternion x y z w: 10 numbers, deck-module's `Sensor::Motion`), else empty. Latest wins: on QUIC a datagram; one not newer than the last from that phone is dropped (by the relay and by the receiving client); only a handheld (it joined with a token) sends it; never logged or replayed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandMotion {
	pub t: f64,
	pub status: MotionStatus,
	pub v: Vec<f64>,
}

/// #1214: a phone's motion sensor as it says it – the words of deck-module's `Status` (ctx.rs `word`) a phone can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MotionStatus {
	#[serde(rename = "live")]
	Live,
	#[serde(rename = "denied")]
	Denied,
	#[serde(rename = "unavailable")]
	Unavailable,
}

impl MotionStatus {
	pub const fn as_str(self) -> &'static str {
		match self {
			MotionStatus::Live => "live",
			MotionStatus::Denied => "denied",
			MotionStatus::Unavailable => "unavailable",
		}
	}
}

/// #469: what the phone tracks – WebXR (position + rotation), the orientation sensor (rotation only), nothing yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HandMode {
	#[serde(rename = "xr")]
	Xr,
	#[serde(rename = "orientation")]
	Orientation,
	#[serde(rename = "none")]
	None,
}

impl HandMode {
	pub const fn as_str(self) -> &'static str {
		match self {
			HandMode::Xr => "xr",
			HandMode::Orientation => "orientation",
			HandMode::None => "none",
		}
	}
}

/// #469: a handheld → the conductor: what it tracks and whether tracking holds; `ua` its browser. Reliable; sent again after every welcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandState {
	pub mode: HandMode,
	pub tracking: bool,
	/// at most 300 characters (the client trims it)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub ua: Option<String>,
}

/// #469: a handheld → the conductor: Record (`on`) or Stop. Reliable (`hand.recenter`: Recenter, no payload).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandRecord {
	pub on: bool,
}

/// #469: the conductor (the storyboard editor) → its handhelds: the shot it films, whether the handheld camera is on for it, recording and for how long (s). Reliable; sent again after every welcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandView {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub shot: Option<String>,
	pub on: bool,
	pub recording: bool,
	pub seconds: f64,
}

/// #527 (agents/research/SCENE-EVENTS.md §6.4): one linked reader drives a session's story at a time, the newest claim wins – the relay's rule (relay session.rs), no reader key. A reader → relay, `{}`: it drives from now on (deck-space relay.rs `Client::drive`, sent only after the person said yes). Relay → every reader of the session, kept for a resume: who drives now, on each claim and when the driver leaves (`driver` missing: nobody) – the reader before it hears it was taken over, a newcomer that it would take over. The welcome's snapshot carries the same `driver`, presence the conductor's (`readers`, `driver`). A reader joins without driving: only the driver's `story` goes on.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ReaderDrive {
	/// the driving reader's client id (relay → reader only)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub driver: Option<String>,
}

/// (agents/research/LIVE-CAMERAS.md) a camera of the live session a phone can hold. `id` its address (`scene:<id> > shot:<id>`, a scene's primary camera); `for` who may take it (the one condition control, any one fact; none: anyone with the code), only the conductor sees it; `release_ms` how long without a pose before it returns to its owner (none: only Leave, a take-over or the conductor frees it). The relay adds who holds it now (`holder`, its name `nick`) and whether that phone is away (`away`: it dropped; its claim is kept for its return).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiveCamera {
	pub id: String,
	/// its name for people (none: the id)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub label: Option<String>,
	#[serde(rename = "for", default, skip_serializing_if = "Option::is_none")]
	pub r#for: Option<Admits>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub release_ms: Option<u64>,
	/// the holding phone's client id (relay → client)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub holder: Option<String>,
	/// the holder's name, if it has one (relay → client)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub nick: Option<String>,
	/// the holder dropped and has not come back yet (relay → client)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub away: Option<bool>,
}

/// conductor → relay: the session's cameras (the relay keeps them). Relay → client, when it joins and whenever its view changed: the conductor every camera with its filter, a reader the cameras it may take, a deck every camera – each with who holds it now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cameras {
	pub cameras: Vec<LiveCamera>,
}

/// a reader → relay: it takes the camera `camera` (sent after the person said yes; the newest claim wins, the holder before hears it in `cameras` and may take it back). `key`: the phone's own secret kept in its browser – a phone that comes back (a drop, a reload) claims with `resume`, which the relay grants only while the camera's holder is still this key. A phone holds one camera: a claim lets its other one go.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraClaim {
	pub camera: String,
	pub key: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub resume: Option<bool>,
}

/// a reader → relay: it lets the camera go (Leave).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraLeave {
	pub camera: String,
}

/// conductor → relay: the phone `client` holds the camera `camera` from now on, whoever held it (its old camera returns to its owner); `camera` empty: the conductor frees what the phone holds. `client` empty (a show row's `camera` word): the relay picks the phone – the first, by client id, that holds another camera and passes `where` (its group, device and proven account, the one filter).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraForce {
	pub client: String,
	pub camera: String,
	#[serde(rename = "where", default, skip_serializing_if = "Option::is_none")]
	pub r#where: Option<Filter>,
}

/// conductor → relay → the phone holding `camera`: the camera's settings (lens, height, its name, its rule …) as the deck is flashed. The relay keeps the last one per camera and sends it to each new holder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CameraFlash {
	pub camera: String,
	pub settings: Loose,
}

/// #442: a deck → relay → the group `decks`: the absolute addresses its far world nodes name (deck-space rig/address.rs: `/deck:<name>/scene:<id>/character:<id>/<track>:<node>.<port>`), sent on each welcome and again every 10 s while it has any (a subscription not refreshed for 30 s lapses). The deck whose name and rig the address names answers with `deck.events` to this client; the relay never parses an address. Ordered, not kept for replay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckListen {
	pub addresses: Vec<String>,
}

/// #442: a deck → relay → one subscriber (`to.client`): what left the event outputs it asked for, in order, as deck-events events by name – the world node's `listen` filters them on arrival. Ordered, never merged or replayed (a value stream, not state).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckEvents {
	pub events: Vec<DeckEvent>,
}

/// A deck's current hosted draft canvas addresses, sent only to its relay. An empty canvas list withdraws the offer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckDraft {
	pub deck: String,
	pub chapter: String,
	pub canvases: Vec<DeckDraftCanvas>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckDraftCanvas {
	pub scene: String,
	pub representation: String,
}

/// Ask for hosted drafts available from the destination chapter's toon.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckDraftQuery {
	pub chapter: String,
}

/// The relay's private response to a draft query. Each returned draft passed the signed toon grant for both chapter toons. This response is never in the session snapshot or replay.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckDraftSources {
	pub chapter: String,
	pub drafts: Vec<DeckDraft>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckEvent {
	/// the absolute address the subscriber asked for
	pub address: String,
	/// the event's name (`music.note`, `story.cue`)
	pub name: String,
	/// its numeric props by key (`pitch`, `vel`, `key`, `glide` …)
	pub props: std::collections::HashMap<String, f64>,
	/// a note's length in seconds (beats become seconds on the sender's tempo map); missing = a moment
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub dur_s: Option<f64>,
	/// #1194: a canvas event (`deck:<deck>/story:<chapter>/<scene>/<rep>#<event>`): the name of the deck it left (its `deck.toml` name); missing on a rig's event
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub origin: Option<String>,
	/// #1194: a canvas event: the opaque ids (FNV-1a 64, hex, made with the deck's name) of the wire ends its chain already fired, so a loop through several decks stops where it closes. No canvas, scene or spore name leaves a deck; only that deck can tell an id from a stranger's
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub trail: Option<Vec<String>>,
	/// #1194: a canvas event: how often each loop spore (opaque id) let the chain through, so a loop's rounds count across decks
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub rounds: Option<std::collections::HashMap<String, u64>>,
}

/// #195: conductor → relay → the decks (the group `decks`, or only the client ids in `decks`): fetch what this scene needs into the cache – the same scene-content request (`GET /api/library/scene-content`) and cache as a deck's own scene, skipping what is there – and answer `deck.synced`. Only the conductor sends it; the relay logs it and keeps the last one for the snapshot, so a deck that joins later syncs too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneSync {
	/// the scene / show id the sync is for (`deck.synced` names it back)
	pub scene: String,
	/// set ids – each deck fetches the set's 3D at its own quality
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub sets: Option<Vec<String>>,
	/// character ids – every portrait the API lists
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub characters: Option<Vec<String>>,
	/// #513: published scenes, `scene:<id>` or `scene:<id>@<v>` – each deck fetches the document and what it needs through the core's loader (deck-space published.rs) into its cache, and the scene's sets and characters as if the push named them; nothing plays. Its item is the reference as written
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub scenes: Option<Vec<String>>,
	/// #191: lent beings – reserved, no deck reads it yet
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub beings: Option<Vec<String>>,
	/// only these client ids (missing = every deck)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub decks: Option<Vec<String>>,
}

/// #195: syncing = files still to settle; ready = every item is in the cache; missing = settled, but some item is not there (`why`); offline = the API can't be reached and some item is not in the cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SyncState {
	#[serde(rename = "syncing")]
	Syncing,
	#[serde(rename = "ready")]
	Ready,
	#[serde(rename = "missing")]
	Missing,
	#[serde(rename = "offline")]
	Offline,
}

impl SyncState {
	pub const fn as_str(self) -> &'static str {
		match self {
			SyncState::Syncing => "syncing",
			SyncState::Ready => "ready",
			SyncState::Missing => "missing",
			SyncState::Offline => "offline",
		}
	}
}

/// #220: a deck's render quality level, cheapest first – the hardware tiers S / M / L / XL (deck/HARDWARE.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum QualityLevel {
	#[serde(rename = "low")]
	Low,
	#[serde(rename = "medium")]
	Medium,
	#[serde(rename = "high")]
	High,
	#[serde(rename = "ultra")]
	Ultra,
}

impl QualityLevel {
	pub const fn as_str(self) -> &'static str {
		match self {
			QualityLevel::Low => "low",
			QualityLevel::Medium => "medium",
			QualityLevel::High => "high",
			QualityLevel::Ultra => "ultra",
		}
	}
}

/// #220: a deck → relay, when its quality changes (at once) and its frame time moved (at most every 2 s): the level it renders at now, the render scale (× the screen; > 1 supersamples), whether the governor steps it (`auto`) and the mean frame interval (ms). The relay keeps the last one per client and hands it to the conductor in presence (`quality`), next to the link.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckQuality {
	pub level: QualityLevel,
	pub scale: f64,
	pub auto: bool,
	/// ms, the mean of the last half second
	pub frame: f64,
	/// the level chosen (the governor steps at most up to it); missing = `level`
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub ceiling: Option<QualityLevel>,
}

/// #195: a deck → relay → the conductor, while it works on a `scene.sync` (progress) and when it is done – like `media.ready`. Items are `scene:<id>[@<v>]` (#513), `set:<id>` and `character:<id>`; one in neither list is still syncing. The relay keeps each deck's last one for the conductor's snapshot (`synced`) and marks a deck ready in presence once its state is ready.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckSynced {
	pub scene: String,
	pub state: SyncState,
	/// files settled (fetched, cached or failed)
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub done: Option<u64>,
	/// files the items need
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub total: Option<u64>,
	/// bytes downloaded for this sync
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub bytes: Option<u64>,
	pub ready: Vec<String>,
	pub missing: Vec<String>,
	/// the reason per missing item
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub why: Option<std::collections::HashMap<String, String>>,
}

/// A deck's being in the conductor's snapshot: its graph and its latest values (all of them, folded).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeckState {
	pub graph: DeckGraph,
	pub values: std::collections::HashMap<String, Vec<f64>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub mood: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pickup {
	pub item: String,
	pub placement: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct React {
	pub kind: String,
}

/// One message for a device, resolved against the venue patch. `midi`: raw bytes (status + data). `osc`: address + typed args. `dmx`: channel values of the outlet's universe (a look resolves to one per fixture).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "p")]
pub enum DeviceMsg {
	#[serde(rename = "midi")]
	Midi(MidiBytes),
	#[serde(rename = "osc")]
	Osc(OscMessage),
	#[serde(rename = "dmx")]
	Dmx(DmxMessage),
}

impl DeviceMsg {
	/// The `kind` string on the wire.
	pub fn kind(&self) -> &'static str {
		match self {
			DeviceMsg::Midi(_) => "midi",
			DeviceMsg::Osc(_) => "osc",
			DeviceMsg::Dmx(_) => "dmx",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiBytes {
	pub bytes: Vec<u8>,
}

/// One OSC argument, typed (JSON alone cannot tell 2 from 2.0). On the wire: int32, float32, string, bool. Blobs / timetags come when something needs them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "p")]
pub enum OscArg {
	#[serde(rename = "int")]
	Int(i64),
	#[serde(rename = "float")]
	Float(f64),
	#[serde(rename = "string")]
	String(String),
	#[serde(rename = "bool")]
	Bool(bool),
}

impl OscArg {
	/// The `kind` string on the wire.
	pub fn kind(&self) -> &'static str {
		match self {
			OscArg::Int(_) => "int",
			OscArg::Float(_) => "float",
			OscArg::String(_) => "string",
			OscArg::Bool(_) => "bool",
		}
	}
}

/// An OSC message (in or out): the address pattern and its arguments. Bundles are flattened by the adapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OscMessage {
	/// `/like/this`
	pub address: String,
	pub args: Vec<OscArg>,
}

/// DMX out (#187): `values` from channel `ch` on (1-based; ch + values − 1 ≤ 512) in the outlet's universe; `fade` ms from the current values (missing / 0 = at once). Several ranges = several messages in `msgs`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DmxMessage {
	pub ch: u64,
	pub values: Vec<u8>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub fade: Option<u64>,
}

/// relay → bridge: play `msgs` on `outlet` at `at`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
	pub outlet: String,
	pub msgs: Vec<DeviceMsg>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub at: Option<i64>,
}

/// bridge → conductor: MIDI / OSC in, mapped to actions there.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceIn {
	pub outlet: String,
	pub msg: DeviceMsg,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
	/// midi · osc · dmx-artnet · …
	pub adapter: String,
	pub name: String,
	pub direction: String,
}

/// bridge → relay: the ports the bridge sees, for the patch UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Devices {
	pub ports: Vec<Port>,
}

/// relay → client (not in B.6; the relay's refusals: bad hello, unknown kind, rate limit).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Error {
	pub code: String,
	pub message: String,
}

pub const PROTOCOL_VERSION: i64 = 1;
