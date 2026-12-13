// GENERATED from server/schema/api/spore-network.schema.json by server/schema/generate.ts – edit the source, run `npm run generate`.
// One level of the spore network as a weave (#763, agents/research/redesign/NETWORK.md §4; owner 2026-11-21: the tab is "Spores", connecting is "weaving"): the spores and threads a scope's projector computes from its documents, drawn by every canvas – the creator's Spores tab, the native deck editor, the Reception tab, the MCP. The documents stay the truth; a weave is never stored (only its canvas). Each scope's projector lives where that scope's rules live (story: shared/content; XR: the OSCT logic package; show and rig: the Rust core). Edit this file, run `npm run generate` (server/schema/generate.ts writes the Rust and TS types), commit the outputs; spore-network.vectors.json holds the weaves every language reads. The `Gesture` union (#1210) is the widget's wire: what the canvas's widget (deck-spores in wasm, deck/spores-web/src/lib.rs) hands its host, the page reads with these types.
#![allow(clippy::all)]
use serde::{Deserialize, Serialize};

/// A payload whose shape is not fixed yet: any JSON object.
pub type Loose = serde_json::Map<String, serde_json::Value>;

/// What travels on a port or thread – deck-kit's one signal table (deck/kit/src/base/signal.rs, owner 2026-11-17 [design]): its shapes and colours draw every port and thread. OSCT's `value` is `control`, its `node` is `address`, its `media` is `picture`. `job` is a run that starts, progresses and ends (a generation, a night run, a publish); `asset` is a reference to a Library asset of any kind (a picture that arrived, an approved text) – owner 2026-11-21: spores get job and asset signals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Signal {
	#[serde(rename = "event")]
	Event,
	#[serde(rename = "control")]
	Control,
	#[serde(rename = "clock")]
	Clock,
	#[serde(rename = "audio")]
	Audio,
	#[serde(rename = "picture")]
	Picture,
	#[serde(rename = "address")]
	Address,
	#[serde(rename = "vote")]
	Vote,
	#[serde(rename = "scene")]
	Scene,
	#[serde(rename = "far")]
	Far,
	#[serde(rename = "job")]
	Job,
	#[serde(rename = "asset")]
	Asset,
}

impl Signal {
	pub const fn as_str(self) -> &'static str {
		match self {
			Signal::Event => "event",
			Signal::Control => "control",
			Signal::Clock => "clock",
			Signal::Audio => "audio",
			Signal::Picture => "picture",
			Signal::Address => "address",
			Signal::Vote => "vote",
			Signal::Scene => "scene",
			Signal::Far => "far",
			Signal::Job => "job",
			Signal::Asset => "asset",
		}
	}
}

/// Which documents a weave projects: `story` chapters and toons, `xr` experiences, `show` rows and cells, `rig` rigs and instruments, `scene` deck scenes, `creator` the creator's own events that can trigger spores (a night run, a publish, a draft saved, a job triggered, a picture arriving in another spore, a budget authorized, a Kanon text or script approved, a storyboard cut, a chapter's status changed – owner 2026-11-21), `network` the spore network's levels above them all. Only a projector writes it: a canvas never asks it what kind it is, it is opened with a `Startup` (#1204).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Scope {
	#[serde(rename = "story")]
	Story,
	#[serde(rename = "xr")]
	Xr,
	#[serde(rename = "show")]
	Show,
	#[serde(rename = "rig")]
	Rig,
	#[serde(rename = "scene")]
	Scene,
	#[serde(rename = "creator")]
	Creator,
	#[serde(rename = "network")]
	Network,
}

impl Scope {
	pub const fn as_str(self) -> &'static str {
		match self {
			Scope::Story => "story",
			Scope::Xr => "xr",
			Scope::Show => "show",
			Scope::Rig => "rig",
			Scope::Scene => "scene",
			Scope::Creator => "creator",
			Scope::Network => "network",
		}
	}
}

/// The driver that runs a spore (the runtimes): the `reader` (the VN runner), `xr` (OSCT's engine in the reader), the `conductor`, a `deck` (the engine, its own audio context), the `server` (jobs, generations), the `editor` (authoring-time nodes only, never at reading time).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Driver {
	#[serde(rename = "reader")]
	Reader,
	#[serde(rename = "xr")]
	Xr,
	#[serde(rename = "conductor")]
	Conductor,
	#[serde(rename = "deck")]
	Deck,
	#[serde(rename = "server")]
	Server,
	#[serde(rename = "editor")]
	Editor,
}

impl Driver {
	pub const fn as_str(self) -> &'static str {
		match self {
			Driver::Reader => "reader",
			Driver::Xr => "xr",
			Driver::Conductor => "conductor",
			Driver::Deck => "deck",
			Driver::Server => "server",
			Driver::Editor => "editor",
		}
	}
}

/// A spore's family – how a canvas draws it and what a gesture may do. `container` can be entered (a chapter, a group, a row, a cell, a track); `world` comes from outside the level with an image of its origin (MIDI, clock, carrier bag, VN state); `free` lives only in the canvas (a reference, a generation, a manual instruction – OSCT L11–L13); `far` is a stub's far end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Family {
	#[serde(rename = "event")]
	Event,
	#[serde(rename = "rule")]
	Rule,
	#[serde(rename = "action")]
	Action,
	#[serde(rename = "variable")]
	Variable,
	#[serde(rename = "entity")]
	Entity,
	#[serde(rename = "scene")]
	Scene,
	#[serde(rename = "plugin")]
	Plugin,
	#[serde(rename = "container")]
	Container,
	#[serde(rename = "sound")]
	Sound,
	#[serde(rename = "world")]
	World,
	#[serde(rename = "free")]
	Free,
	#[serde(rename = "far")]
	Far,
}

impl Family {
	pub const fn as_str(self) -> &'static str {
		match self {
			Family::Event => "event",
			Family::Rule => "rule",
			Family::Action => "action",
			Family::Variable => "variable",
			Family::Entity => "entity",
			Family::Scene => "scene",
			Family::Plugin => "plugin",
			Family::Container => "container",
			Family::Sound => "sound",
			Family::World => "world",
			Family::Free => "free",
			Family::Far => "far",
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
	#[serde(rename = "in")]
	In,
	#[serde(rename = "out")]
	Out,
}

impl Direction {
	pub const fn as_str(self) -> &'static str {
		match self {
			Direction::In => "in",
			Direction::Out => "out",
		}
	}
}

/// How a thread crosses runtimes: `same` (one runtime), `relay` (the Live relay), `navigation` (the reader moves to another place), `savegame` (a variable or item read elsewhere).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Transport {
	#[serde(rename = "same")]
	Same,
	#[serde(rename = "relay")]
	Relay,
	#[serde(rename = "navigation")]
	Navigation,
	#[serde(rename = "savegame")]
	Savegame,
}

impl Transport {
	pub const fn as_str(self) -> &'static str {
		match self {
			Transport::Same => "same",
			Transport::Relay => "relay",
			Transport::Navigation => "navigation",
			Transport::Savegame => "savegame",
		}
	}
}

/// What a port connects to: `cyber` (devices, modules, the engine – called a port) or `organic` (beings, characters, living matter – called a pore). Only the word and the look differ; the signal decides what may connect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Matter {
	#[serde(rename = "cyber")]
	Cyber,
	#[serde(rename = "organic")]
	Organic,
}

impl Matter {
	pub const fn as_str(self) -> &'static str {
		match self {
			Matter::Cyber => "cyber",
			Matter::Organic => "organic",
		}
	}
}

/// One step of the breadcrumb, root first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Level {
	/// The level's address in the one grammar (rig/address.rs), e.g. `chapter:sandbox/1/2`.
	pub address: String,
	pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
	pub id: String,
	pub label: String,
	pub signal: Signal,
	pub dir: Direction,
	/// Several edges may meet here (a multi-in socket).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub many: Option<bool>,
	/// Unused and folded behind the node's `+`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub hidden: Option<bool>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub matter: Option<Matter>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InterfaceAccepts {
	#[serde(rename = "one")]
	One,
	#[serde(rename = "many")]
	Many,
}

impl InterfaceAccepts {
	pub const fn as_str(self) -> &'static str {
		match self {
			InterfaceAccepts::One => "one",
			InterfaceAccepts::Many => "many",
		}
	}
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CarriedKind {
	#[serde(rename = "video")]
	Video,
	#[serde(rename = "still")]
	Still,
	#[serde(rename = "scene")]
	Scene,
	#[serde(rename = "text")]
	Text,
	#[serde(rename = "reference")]
	Reference,
}

impl CarriedKind {
	pub const fn as_str(self) -> &'static str {
		match self {
			CarriedKind::Video => "video",
			CarriedKind::Still => "still",
			CarriedKind::Scene => "scene",
			CarriedKind::Text => "text",
			CarriedKind::Reference => "reference",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InterfaceItem {
	pub id: String,
	pub label: String,
	pub signal: Signal,
	pub dir: Direction,
	/// Concrete kinds carried by this item. An outlet declares one kind. An inlet may list alternatives. Omit for a signal without a more specific kind.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub kinds: Option<Vec<CarriedKind>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub min: Option<f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub max: Option<f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub default: Option<f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub value: Option<f64>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub unit: Option<String>,
	/// The item's own text, where it holds one instead of a number: a prompt spore's prompt (#1177), read through the core's text engine in its PROMPT dialect, or Frame's and Render's look (#1224). Omit for an item without a text.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub text: Option<String>,
	/// An inlet the run can go without (#1178, MASTERS rule 9: a hand-drawn sketch for a shot): unwired, the spore gets an empty input and the canvas still runs. Omit for a required inlet; only an In item may set it.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub optional: Option<bool>,
	/// Signals this inlet also takes, in place of its own: an answer's vote feeds a value, a job ends a run (#1206). Omit for an inlet that takes only its own signal; only an In item may list them.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub also: Option<Vec<Signal>>,
	pub accepts: InterfaceAccepts,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Interface {
	pub items: Vec<InterfaceItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Control {
	#[serde(rename = "scrub")]
	Scrub,
	#[serde(rename = "pills")]
	Pills,
	#[serde(rename = "toggle")]
	Toggle,
	#[serde(rename = "button")]
	Button,
	#[serde(rename = "knob")]
	Knob,
	#[serde(rename = "wave")]
	Wave,
	#[serde(rename = "scope")]
	Scope,
	#[serde(rename = "level")]
	Level,
	#[serde(rename = "steps")]
	Steps,
}

impl Control {
	pub const fn as_str(self) -> &'static str {
		match self {
			Control::Scrub => "scrub",
			Control::Pills => "pills",
			Control::Toggle => "toggle",
			Control::Button => "button",
			Control::Knob => "knob",
			Control::Wave => "wave",
			Control::Scope => "scope",
			Control::Level => "level",
			Control::Steps => "steps",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaceEntry {
	pub item: String,
	pub port: bool,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub control: Option<Control>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub anchor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Faces {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub spore: Option<Vec<FaceEntry>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub inspector: Option<Vec<FaceEntry>>,
	pub body: Vec<FaceEntry>,
}

/// A spore: one thing of a level – a group, a rule, a cell, a module, a generator. Its `kind` is its spore type, registered by a scope's projector, a plugin, a component or a module.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spore {
	/// Unique within the view.
	pub id: String,
	/// The spore type.
	pub kind: String,
	pub family: Family,
	pub label: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub detail: Option<String>,
	/// The clearance a member must hold for this spore to run (a paid spore's, #1147); none: any member may.
	/// A spore made from an add row keeps the row's clearance here, so a canvas can say what one costs to run.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub clearance: Option<String>,
	/// What the spore is, in the one grammar.
	pub address: String,
	pub driver: Driver,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub interface: Option<Interface>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub faces: Option<Faces>,
	pub ports: Vec<Port>,
	/// The address of the level a double-click opens; none: a leaf.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub enter: Option<String>,
	/// True when the scope offers an editor for this spore's address.
	#[serde(rename = "canOpenEditor", default, skip_serializing_if = "Option::is_none")]
	pub can_open_editor: Option<bool>,
	/// An asset reference for the spore's image (a world spore's origin, a preview).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub picture: Option<String>,
	/// The document field that stores this spore; none: derived by the projector.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub home: Option<Home>,
}

/// One end of a thread: a spore and one of its ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct End {
	pub spore: String,
	pub port: String,
}

/// The one document field that holds a thread or a spore: an edit is an op on it. None on a thread: derived (a by-name join, a computed link).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Home {
	/// The document's address, e.g. `rig:crow`, `chapter:sandbox/1/2`, `show:demo`.
	pub doc: String,
	/// A JSON pointer into the document.
	pub path: String,
}

/// A thread woven between two spores' ports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Thread {
	pub id: String,
	pub from: End,
	pub to: End,
	pub signal: Signal,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub label: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub home: Option<Home>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub crosses: Option<Transport>,
	/// A bundle of this many threads of one kind between one pair.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StubBus {
	pub label: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub channels: Option<u64>,
}

/// A cable that leaves the level. Its local item is named directly or by the from end of its thread for out and the to end for in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stub {
	/// The thread's id; its spore at the level's edge is a `far` spore.
	pub thread: String,
	pub side: Direction,
	/// The outside address of a non-audio stub.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub far: Option<String>,
	pub label: String,
	pub signal: Signal,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub bus: Option<StubBus>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub local: Option<End>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub crosses: Option<Transport>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Severity {
	#[serde(rename = "error")]
	Error,
	#[serde(rename = "warning")]
	Warning,
}

impl Severity {
	pub const fn as_str(self) -> &'static str {
		match self {
			Severity::Error => "error",
			Severity::Warning => "warning",
		}
	}
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Problem {
	/// A spore's or a thread's id.
	pub at: String,
	pub severity: Severity,
	pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Group {
	pub id: String,
	pub label: String,
	/// `#rrggbb`.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub colour: Option<String>,
	/// The spores it frames – the one place a spore's group is kept.
	pub spores: Vec<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub folded: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Note {
	pub id: String,
	pub text: String,
	/// Who wrote it (the member's name).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub author: Option<String>,
	/// The spore it sits beside; none: after the weave.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub near: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Point {
	pub x: f64,
	pub y: f64,
}

/// Authoring data beside the documents, never played – the shape deck-show keeps per row (deck/show/src/canvas.rs): groups, notes, spores folded (true) or opened (false) by hand over how they come, positions placed by hand (rem) over the auto layout.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Canvas {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub groups: Option<Vec<Group>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub notes: Option<Vec<Note>>,
	/// By spore id: folded (true) or opened (false) by hand; none: as it comes.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub folded: Option<std::collections::HashMap<String, bool>>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub placed: Option<std::collections::HashMap<String, Point>>,
}

/// One level of the spore network: its spores, the threads woven between them, the threads that leave it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Weave {
	pub scope: Scope,
	/// The level's address.
	pub context: String,
	/// The toons this canvas is opened on.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub toons: Option<Vec<String>>,
	pub levels: Vec<Level>,
	pub spores: Vec<Spore>,
	pub threads: Vec<Thread>,
	pub stubs: Vec<Stub>,
	pub problems: Vec<Problem>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub canvas: Option<Canvas>,
	/// The document and the pointer that store this level; none: a projection no document stores as such.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub home: Option<Home>,
}

/// A spore the canvas is opened with: an in spore that feeds it (a slot's source) or an out spore it ends in (a slot's output, a rig's outlet, a row's fire). Its id is the spore's on the canvas; its one item says what it carries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Required {
	pub id: String,
	pub label: String,
	/// What the spore is, in the one grammar; omit when it is the canvas's own (an output).
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub address: Option<String>,
	pub item: InterfaceItem,
	/// The canvas cannot take it off.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub locked: Option<bool>,
}

/// The member's rights on this canvas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Who {
	/// The member may change what the canvas's home stores.
	pub edit: bool,
}

/// The facts a canvas is opened with (#1204): nothing past opening asks what kind of canvas it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Startup {
	/// The address the canvas is opened on: a slot, a rig level, a show's row.
	pub on: String,
	pub requires: Vec<Required>,
	pub home: Home,
	/// This use shares a weave whose home is elsewhere.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub instance: Option<bool>,
	pub who: Who,
}

/// A line of a spore's menu as the core lists it (deck-spores menu.rs): its id, its words, whether it can be done now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MenuAction {
	pub id: String,
	pub label: String,
	pub enabled: bool,
}

/// A row of the canvas's add menu (deck-spores menu.rs `add_rows`): what adding it would do, its family, and why it cannot be added now (null: it can).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AddAction {
	pub id: u64,
	pub label: String,
	pub detail: String,
	pub family: String,
	pub reason: Option<String>,
}

/// One spore carried to a place: the canvas rems the host writes into the document's placed places.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SporeMove {
	pub spore: String,
	pub at: Point,
}

/// The wire an added spore brings with it (deck-protocol spore_checks.rs `SporeJoin`): from which end it comes, into which inlet.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SporeJoin {
	pub from: End,
	pub inlet: String,
}

/// One of a spore's connections as the Inspector lists it (deck-spores weave.rs `connections`): in or out, the spore's own port, the far end as a person reads it, and where it goes – a spore of this level, or a far address to follow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Connection {
	pub dir: Direction,
	pub port: String,
	pub far: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub spore: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub address: Option<String>,
}

/// Which version of a spore's results a canvas shows (deck-spores results/pick.rs `Policy`): `latest` (the newest), `manual` (picked by hand), `condition` (the first that meets one), `judge` (a judge spore decides).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PickPolicy {
	#[serde(rename = "latest")]
	Latest,
	#[serde(rename = "manual")]
	Manual,
	#[serde(rename = "condition")]
	Condition,
	#[serde(rename = "judge")]
	Judge,
}

impl PickPolicy {
	pub const fn as_str(self) -> &'static str {
		match self {
			PickPolicy::Latest => "latest",
			PickPolicy::Manual => "manual",
			PickPolicy::Condition => "condition",
			PickPolicy::Judge => "judge",
		}
	}
}

/// An edit of a canvas's results (deck-spores results/edit.rs `Command`), named by its `op`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op")]
pub enum ResultCommand {
	/// Move these results by this many canvas units.
	#[serde(rename = "move")]
	Move {
		ids: Vec<String>,
		dx: f64,
		dy: f64,
	},
	/// Group these results.
	#[serde(rename = "group")]
	Group {
		ids: Vec<String>,
	},
	/// Pick this result by hand.
	#[serde(rename = "pick")]
	Pick {
		id: String,
	},
	/// Delete this result.
	#[serde(rename = "delete")]
	Delete {
		id: String,
	},
	/// Fold this result.
	#[serde(rename = "fold")]
	Fold {
		id: String,
	},
	/// Ungroup this group.
	#[serde(rename = "ungroup")]
	Ungroup {
		id: String,
	},
	/// Change which version of the results the canvas shows.
	#[serde(rename = "policy")]
	Policy {
		policy: PickPolicy,
	},
}

impl ResultCommand {
	/// The `op` string on the wire.
	pub fn op_str(&self) -> &'static str {
		match self {
			ResultCommand::Move { .. } => "move",
			ResultCommand::Group { .. } => "group",
			ResultCommand::Pick { .. } => "pick",
			ResultCommand::Delete { .. } => "delete",
			ResultCommand::Fold { .. } => "fold",
			ResultCommand::Ungroup { .. } => "ungroup",
			ResultCommand::Policy { .. } => "policy",
		}
	}
}

/// What the canvas's widget hands its host (#1210): one gesture of deck-spores input.rs, a menu with the core's lines, a wiring the host carries out, or an edit of the results. The widget decides; the host does what only it can do to its documents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Gesture {
	/// Open a level on the breadcrumb path.
	#[serde(rename = "level")]
	Level {
		address: String,
	},
	/// Open the address in its editor.
	#[serde(rename = "openEditor")]
	OpenEditor {
		address: String,
	},
	/// Open a spore's inside.
	#[serde(rename = "enter")]
	Enter {
		address: String,
	},
	/// Follow the address carried by a border row.
	#[serde(rename = "follow")]
	Follow {
		address: String,
	},
	/// A control's value set.
	#[serde(rename = "set")]
	Set {
		spore: String,
		item: String,
		value: f64,
	},
	/// A spore's held text pressed (Frame's or Render's look): the host offers what it may become.
	#[serde(rename = "text")]
	Text {
		spore: String,
		item: String,
	},
	/// A button pressed.
	#[serde(rename = "fire")]
	Fire {
		spore: String,
		item: String,
	},
	/// Fold or open a spore, or a group's pill (`group:<id>`).
	#[serde(rename = "fold")]
	Fold {
		spore: String,
	},
	/// Group these spores.
	#[serde(rename = "group")]
	Group {
		spores: Vec<String>,
	},
	/// A note beside this spore (null: after the weave), to be typed.
	#[serde(rename = "note")]
	Note {
		near: Option<String>,
	},
	/// A group's label to be typed, by its index in the canvas.
	#[serde(rename = "renameGroup")]
	RenameGroup {
		group: u64,
	},
	/// A group's colour to change, by its index in the canvas.
	#[serde(rename = "recolourGroup")]
	RecolourGroup {
		group: u64,
	},
	/// A group to fold, by its index in the canvas.
	#[serde(rename = "foldGroup")]
	FoldGroup {
		group: u64,
	},
	/// A note to be typed, by its index in the canvas.
	#[serde(rename = "editNote")]
	EditNote {
		note: u64,
	},
	/// A port pressed: a thread starts or lifts there.
	#[serde(rename = "takePort")]
	TakePort {
		spore: u64,
		outlet: bool,
		port: u64,
	},
	/// A spore pressed at `at`: the host may carry it.
	#[serde(rename = "takeSpore")]
	TakeSpore {
		spore: String,
		at: Vec<f64>,
	},
	/// Spores carried and let go: each to its place (canvas rems), for the host that owns the document to write.
	#[serde(rename = "move_spores")]
	MoveSpores {
		moves: Vec<SporeMove>,
	},
	/// A spore's inside to fetch (the level at `address`) and hand back to unfold in place.
	#[serde(rename = "unfold")]
	Unfold {
		spore: String,
		address: String,
	},
	/// A change asked of this spore was refused: `text` says why.
	#[serde(rename = "refused")]
	Refused {
		#[serde(default, skip_serializing_if = "Option::is_none")]
		spore: Option<String>,
		text: String,
	},
	/// A spore's menu to open at `at` (its lines as the core lists them).
	#[serde(rename = "menu")]
	Menu {
		spore: String,
		at: Vec<f64>,
		actions: Vec<MenuAction>,
	},
	/// The add menu to open at `at` (its rows as the provider offers them).
	#[serde(rename = "addMenu")]
	AddMenu {
		menu: u64,
		at: Vec<f64>,
		actions: Vec<AddAction>,
	},
	/// The spore chosen from the add menu, with the wire it brings (null: none).
	#[serde(rename = "add_spore")]
	AddSpore {
		spore_kind: String,
		wire: Option<SporeJoin>,
	},
	/// A thread woven from one end to another.
	#[serde(rename = "weave")]
	Weave {
		from: End,
		to: End,
	},
	/// A thread cut.
	#[serde(rename = "cut")]
	Cut {
		thread: String,
	},
	/// A thread reconnected to another end.
	#[serde(rename = "reconnect")]
	Reconnect {
		thread: String,
		to: End,
	},
	/// An edit of the results the canvas's home stores, carried out by the host that owns the document.
	#[serde(rename = "result_edit")]
	ResultEdit {
		home: String,
		level: String,
		command: ResultCommand,
	},
}

impl Gesture {
	/// The `kind` string on the wire.
	pub fn kind_str(&self) -> &'static str {
		match self {
			Gesture::Level { .. } => "level",
			Gesture::OpenEditor { .. } => "openEditor",
			Gesture::Enter { .. } => "enter",
			Gesture::Follow { .. } => "follow",
			Gesture::Set { .. } => "set",
			Gesture::Text { .. } => "text",
			Gesture::Fire { .. } => "fire",
			Gesture::Fold { .. } => "fold",
			Gesture::Group { .. } => "group",
			Gesture::Note { .. } => "note",
			Gesture::RenameGroup { .. } => "renameGroup",
			Gesture::RecolourGroup { .. } => "recolourGroup",
			Gesture::FoldGroup { .. } => "foldGroup",
			Gesture::EditNote { .. } => "editNote",
			Gesture::TakePort { .. } => "takePort",
			Gesture::TakeSpore { .. } => "takeSpore",
			Gesture::MoveSpores { .. } => "move_spores",
			Gesture::Unfold { .. } => "unfold",
			Gesture::Refused { .. } => "refused",
			Gesture::Menu { .. } => "menu",
			Gesture::AddMenu { .. } => "addMenu",
			Gesture::AddSpore { .. } => "add_spore",
			Gesture::Weave { .. } => "weave",
			Gesture::Cut { .. } => "cut",
			Gesture::Reconnect { .. } => "reconnect",
			Gesture::ResultEdit { .. } => "result_edit",
		}
	}
}
