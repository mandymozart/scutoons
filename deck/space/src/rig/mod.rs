//! Instruments, presets and character rigs (#191, research/INSTRUMENTS.md): the data a being's sound is made of.
//! - instrument.rs – a patch of the node graph with its exposed parameters and a kind (drum, lead, pad, voice …)
//! - preset.rs – values + routing changes + mappings for one instrument, with a parent (derivatives, lineage)
//! - rig_preset.rs – a named set of every knob of one rig, saved on purpose, factory ones derived (`origin`)
//! - extend.rs – a rig that extends another (`extends`), its take-over tracks and off flags; the default character rig
//!   (`character.default`), the fallback
//! - body.rs – a rig's 3D body (the model the stage draws where it stands) and the rigs attached at its body's spots
//! - assign.rs – the assignment (#283): which characters have a default rig, a draft rig's bundle from the catalog
//! - bundle.rs – a rig with what it names (scene-content's answer) → the played scene + the page's knobs
//! - content.rs – scene-content's answer (its rigs, instruments, presets with their versions) → a bundle per holder
//! - engine.rs – a flattened rig split for live-core (deck-engine in the browser): the kinds it carries, and the rest
//! - horizon.rs – the mood horizon: the moods reachable next, played ahead (deck-events' horizon), swapped on the trigger
//! - flatten.rs – a rig as one playable scene (the tracks summed into audio_out, the routes as links)
//! - validate.rs – an instrument / preset / rig document checked with what it names (#313: the API's catalog writes via
//!   deck/build `POST /validate`, the creator's hints via space-web)
//! - wiring.rs – a played scene's nodes, ports and links as the rig designer's Nodes tab draws them (#282)
//! - policy.rs – a code rig's policy (#408): the module that drives the tracks through path targets, its checks and the
//!   paths it owns
//! - face.rs – `Rig::describe`: what a rig lists to the editor and the validator (tracks, addressable inputs, the policy)
//! - address.rs – the one address format every cable, value and stick is written in, and `Reach`: how far an address
//!   may reach from its document (#432, research/MODULE-WIRING.md §3)
//! - edit.rs – a graph gesture as one change of the one document that holds the cable or node (`Op`, #434), "used by N",
//!   and the text view: the same document as TOML
//! - here – a rig: a character's (or a scene object's, #210) tracks, each an instrument + its default preset, routes
//!   between tracks and to the being's look, and per-persona / per-mood variants; `Rig::play` resolves it.
//!
//! JSON (the platform's entity documents) and TOML (the core set in the deck image) read the same serde forms. A check
//! lists every problem it finds at its cable, node or track (problem.rs), not the first alone.
pub mod address;
pub mod assign;
pub mod extend;
/// #477: a toon's address book (the server's), narrowed for the deck editor's typeahead
pub mod book;
pub mod body;
pub mod build;
pub mod edit;
pub mod bundle;
pub mod content;
pub mod engine;
pub mod face;
mod flatten;
pub mod horizon;
pub mod instrument;
pub mod policy;
pub mod preset;
pub mod rig_preset;
pub mod template;
pub mod validate;
pub mod weave;
pub mod spore_face;
pub mod spore_group;
pub mod wiring;

pub use bundle::{Bundle, Diff, HeldPreset, Knob, Played, PresetChoice, Stream};
pub use face::RigFace;
pub use policy::Policy;
pub use horizon::Prebuilt;
pub use instrument::{Expose, Instrument, InstrumentKind, Patch};
pub use preset::{Mapping, Preset, PresetBook, Resolved};
pub use rig_preset::RigPreset;

use crate::problem::Problems;
use crate::world::{Source, World};
use address::{Address, Leaf};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// a locale map (`{ de, en }`), the platform's text form
pub type Text = BTreeMap<String, String>;

/// How a deck holds a definition (#191, the carrier bag #192): lent by a conductor for one scene, owned in the member's
/// carrier bag, or core – shipped in the deck image.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hold {
    Lent,
    Owned,
    Core,
}

/// What a holder may do (owner 2026-10-30: "the definition says who may save, copy or change it").
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Right {
    /// load and hear it
    Play,
    /// turn its knobs live (not saved)
    Tweak,
    /// save a derivative (a child preset) into one's carrier bag
    Derive,
    /// save a copy without the lineage
    Copy,
}

/// Rights per way of holding, carried by every definition. Default: lent = play + tweak, core = + derive, owned = all.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Rights {
    pub lent: Vec<Right>,
    pub owned: Vec<Right>,
    pub core: Vec<Right>,
}

impl Default for Rights {
    fn default() -> Self {
        use Right::*;
        Rights { lent: vec![Play, Tweak], owned: vec![Play, Tweak, Derive, Copy], core: vec![Play, Tweak, Derive] }
    }
}

impl Rights {
    pub fn allows(&self, held: Hold, right: Right) -> bool {
        match held {
            Hold::Lent => &self.lent,
            Hold::Owned => &self.owned,
            Hold::Core => &self.core,
        }
        .contains(&right)
    }
}

/// A character's (or object's) set of tracks.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rig {
    /// whose rig: `character.<id>` (`character.<id>.<persona>` for a persona's own) or `item.<id>` – KANON's subjects
    pub subject: String,
    /// the core rig it extends (`character.default`): that rig's tracks and routes play under this one's own (extend.rs)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extends: Option<String>,
    /// the extended rig's tracks turned off – not compiled at all, so they cost nothing (the built-in voice: `["voice"]`)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub off: Vec<String>,
    #[serde(rename = "track")]
    pub tracks: Vec<Track>,
    /// sends and modulation between tracks, and to the being's look (`being:hue`) – everything is audiovisual
    #[serde(default, rename = "route", skip_serializing_if = "Vec::is_empty")]
    pub routes: Vec<Route>,
    /// persona → overrides (applied first)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub personas: BTreeMap<String, Variant>,
    /// mood (the `moods` registry's ids) → overrides (applied after the persona's)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub moods: BTreeMap<String, Variant>,
    #[serde(default)]
    pub rights: Rights,
    /// the two corner sticks of the phone deck, `[[x, y], [x, y]]` (left, right) as addresses of its knobs
    /// (`<track>:<node>.<port>`, a code rig's `policy:<param>`; "" = none); none = the first four knobs (#191, #432)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticks: Option<[[String; 2]; 2]>,
    /// a code rig (#408): the control module that drives the tracks (policy.rs); none = the tables alone
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy: Option<Policy>,
    /// the stage's background while it plays, over its modules' and under a scene's or a show's
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<deck_catalog::Background>,
    /// its 3D body: the model the stage draws where it stands (body.rs); none = its being
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<body::Body>,
    /// the rigs carried at spots of its body (body.rs), each a body part of its own
    #[serde(default, rename = "attach", skip_serializing_if = "Vec::is_empty")]
    pub attached: Vec<body::Attached>,
    /// Faces chosen on this rig's canvas, keyed by the spore's stable rig-relative identity.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spore_faces: BTreeMap<String, spore_face::AuthoredFaces>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spore_groups: Vec<spore_group::SporeGroup>,
    /// Spores authored per level that the rig's instrument does not compile.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spore_canvas: BTreeMap<String, StoredCanvas>,
    /// Authoring snapshots per projected level. Their JSON is the Spores editor's document format.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub spore_results: BTreeMap<String, String>,
    /// The rig preset (`rig-preset:<id>`) loaded into it or saved from it last: what the editor's PRESET line names after a
    /// reload. Nothing plays by it, and readers do not get it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaded_preset: Option<String>,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StoredCanvas {
    #[serde(deserialize_with = "read_stored_spores")]
    #[cfg_attr(feature = "schema", schemars(with = "Vec<serde_json::Value>"))]
    pub spores: Vec<protocol::spore_network::Spore>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[cfg_attr(feature = "schema", schemars(with = "BTreeMap<String, serde_json::Value>"))]
    pub placed: BTreeMap<String, protocol::spore_network::Point>,
}

fn read_stored_spores<'de, D>(deserializer: D) -> Result<Vec<protocol::spore_network::Spore>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let entries = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(entries.into_iter().enumerate().filter_map(|(index, entry)| {
        serde_json::from_value(entry).map_err(|why| {
            tracing::warn!(index, %why, "Skipping malformed stored rig spore");
        }).ok()
    }).collect())
}

/// One track: an instrument, its default preset, its mixer strip.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Track {
    pub id: String,
    pub instrument: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instrument_pin: Option<content::Pin>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preset_pin: Option<content::Pin>,
    #[serde(default = "one")]
    pub gain: f32,
    /// −1 left … 1 right
    #[serde(default)]
    pub pan: f32,
    #[serde(default)]
    pub mute: bool,
    /// the extended rig's track this one takes over: that one is off, this one plays in its place
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<String>,
}

fn one() -> f32 {
    1.0
}

/// `from` / `to` are `<track>:<node>.<port>`; `to` may be `being:<input>` (the space node's hue, glow, light, pulse).
/// Every sounding track reaches the master through its mixer strip; an audio route is a send into another track's audio
/// input (an fx track; `scale` = its level), a control route a modulation, an event route an event cable (#430: many to
/// many, a note source's silent track to a synth's track).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Route {
    pub from: String,
    pub to: String,
    #[serde(default = "one")]
    pub scale: f32,
    #[serde(default)]
    pub offset: f32,
}

/// A persona's or a mood's overrides: another preset per track, and single values (`<track>:<node>.<port>`).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Variant {
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub presets: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, f32>,
}

/// Where a rig's carried parts come from (#1226 U2, body.rs `Attached`): a part's subject (`item.takeyari-exhaust`) →
/// the bundle that plays it; none = the part is left out, and the flatten's notes say so. The scene resolver passes the
/// catalog's rigs, the editor its catalog; `no_parts` is a rig played alone.
pub type Parts<'a> = &'a dyn Fn(&str) -> Option<Bundle>;

/// no carried rigs at hand: a rig played alone
pub fn no_parts(_: &str) -> Option<Bundle> {
    None
}

/// #1226 U6: a route end that enters a rig this one carries – `spot:<spot>/<track>:<node>.<port>`: the spot of the
/// carrier's body, then the part's own compiled node and port (`spot:bottom/voice:voice.cv`). None: no `spot:` place (a
/// track's port or one of the other leaves, checked as they were).
pub(crate) fn part_spot(a: &Address) -> Option<&str> {
    (!a.absolute && a.places.len() == 1 && a.places[0].kind == address::SPOT).then(|| a.places[0].id.as_str())
}

/// What a rig needs to play: the instruments and presets by id (scene-content delivers them, #195), and the descriptor
/// of a code rig's policy module by its name (#408).
#[derive(Debug, Clone, Default)]
pub struct Library {
    pub(crate) invalid_instruments: BTreeMap<String, String>,
    pub(crate) exact_instruments: BTreeMap<String, Exact<Instrument>>,
    pub(crate) exact_presets: BTreeMap<String, Exact<PresetBook>>,
    pub instruments: BTreeMap<String, Instrument>,
    pub presets: PresetBook,
    pub modules: BTreeMap<String, deck_catalog::Descriptor>,
}

type Exact<T> = (content::Pin, std::result::Result<T, String>);

fn exact<'a, T>(table: &'a BTreeMap<String, Exact<T>>, pin: &content::Pin, named: &str) -> Result<&'a T> {
    let key = pin.key();
    let (_, found) = table.get(&key).filter(|(stored, _)| stored == pin && pin.id == named)
        .with_context(|| format!("{key} is missing"))?;
    found.as_ref().map_err(|why| anyhow::anyhow!("{why}"))
}

impl Library {
    pub fn new(instruments: impl IntoIterator<Item = Instrument>, presets: impl IntoIterator<Item = Preset>) -> Library {
        Library {
            instruments: instruments.into_iter().map(|i| (i.id.clone(), i)).collect(),
            presets: PresetBook::new(presets),
            ..Library::default()
        }
    }

    /// the library with these module descriptors (a policy's), by name
    pub fn with_modules(mut self, modules: impl IntoIterator<Item = deck_catalog::Descriptor>) -> Library {
        self.modules.extend(modules.into_iter().map(|d| (d.name.to_string(), d)));
        self
    }

    /// the library's modules registered as node kinds (`module:<name>`), so its rigs build as graphs anywhere – the
    /// browser's, the build service's and the headless host's validation (a loaded module's registration is the same
    /// kind). Done when a checked rig is played: a refused draft's descriptor must never become the newest of its name.
    pub(crate) fn register_modules(&self) {
        for d in self.modules.values() {
            crate::modreg::register(&d.name, &crate::modreg::ModuleDef::of(d));
        }
    }

    pub fn instrument_for(&self, track: &Track) -> Result<&Instrument> {
        match &track.instrument_pin {
            Some(pin) => exact(&self.exact_instruments, pin, &track.instrument),
            None => self.instrument(&track.instrument),
        }
    }

    pub fn presets_for(&self, track: &Track, selected: &str) -> Result<&PresetBook> {
        match &track.preset_pin {
            Some(pin) if track.preset.as_deref() == Some(selected) => exact(&self.exact_presets, pin, selected),
            _ => Ok(&self.presets),
        }
    }

    pub fn instrument(&self, id: &str) -> Result<&Instrument> {
        if let Some(why) = self.invalid_instruments.get(id) {
            bail!("instrument {id}{why}");
        }
        match self.instruments.get(id) {
            Some(i) => Ok(i),
            None => bail!("no instrument '{id}'"),
        }
    }
}

/// A track ready to build: which preset it plays (after the variants) and the patched instrument.
#[derive(Debug, Clone, PartialEq)]
pub struct TrackPatch {
    pub track: String,
    pub preset: Option<String>,
    pub patch: Patch,
    pub report: Vec<ApplyEntry>,
}

/// A scene member's values over its rig's own (#1164): the holder's rig preset's values, then its single numbers,
/// `track:node.port` keyed like a variant's and applied on top of them. Runtime play only – they never persist
/// (the scene document keeps them on the holder; `track:node.port` here addresses a play, never a document).
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct MemberLayers {
    /// the rig preset's values, applied first: a key naming a control the rig no longer has reports `Missing`
    pub preset: BTreeMap<String, f32>,
    /// the holder's numbers, on top: a key naming no node of the rig refuses, a lost control reports `Missing`
    pub values: BTreeMap<String, f32>,
}

impl MemberLayers {
    /// the layers in their order (the rig preset's values, then the holder's numbers), `strict` on the holder's
    /// numbers – a key naming no node of the rig is refused, not just reported
    fn layers(&self) -> impl Iterator<Item = (&String, f32, bool)> {
        self.preset.iter().map(|(k, v)| (k, *v, false)).chain(self.values.iter().map(|(k, v)| (k, *v, true)))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ApplyEntry {
    pub track: Option<String>,
    pub path: String,
    pub requested: f32,
    pub reason: ApplyReason,
    pub used: Option<AppliedValue>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<[f32; 2]>,
}

impl ApplyEntry {
    pub fn knob_path(&self) -> Option<String> {
        self.track.as_deref().map(|track| flatten::prefixed(track, &self.path))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApplyReason {
    PolicyOwned,
    OutOfRange,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "source", rename_all = "snake_case")]
pub enum AppliedValue {
    Scalar { value: f32 },
    PolicyOutput { path: String },
}

impl Rig {
    /// The rig checked against `lib`: unique tracks, known instruments and presets (of the track's instrument), variants
    /// and routes naming known tracks, every route end a relative address of a port (#432: a rig's cable stays relative,
    /// an absolute address sits on a world node), a far world node naming something outside the rig; a code rig's
    /// policy, its targets and who writes which input (policy.rs). Every problem found is listed (problem.rs), at its
    /// track, variant, route or node.
    pub fn check(&self, lib: &Library) -> Result<()> {
        let mut out = Problems::default();
        let rig = format!("rig {}", self.subject);
        if let Some(e) = self.background.as_ref().and_then(deck_catalog::Background::check) {
            out.push(&rig, format!("background: {e}"));
        }
        for e in body::problems(&self.subject, self.body.as_ref(), &self.attached) {
            out.push(&rig, e);
        }
        for (id, d) in &lib.modules {
            if let Some(e) = d.background.as_ref().and_then(deck_catalog::Background::check) {
                out.push(format!("module {id}"), format!("background: {e}"));
            }
        }
        let mut seen = std::collections::BTreeSet::new();
        for t in &self.tracks {
            if !seen.insert(t.id.as_str()) {
                out.push(&rig, format!("track '{}' twice", t.id));
            }
            if t.id.contains([':', '.', '/', '@', '#']) || t.id.chars().any(char::is_whitespace) {
                out.push(&rig, format!("a track id has no ':', '.', '/', '@', '#' or space ({})", t.id));
            }
            if t.id == policy::NODE {
                out.push(&rig, format!("the track id '{}' is reserved for a code rig's policy", t.id));
            }
            if t.id == address::BEING {
                out.push(&rig, format!("the track id '{}' is reserved for the being's look", t.id));
            }
            if t.id == address::SPOT {
                out.push(&rig, format!("the track id '{}' is reserved for a model's spots", t.id));
            }
            if let Err(why) = lib.instrument_for(t) {
                let reason = if t.instrument_pin.is_some() || lib.invalid_instruments.contains_key(&t.instrument) {
                    format!("track '{}'/instrument: {why:#}", t.id)
                } else {
                    format!("unknown instrument \"{}\"", t.instrument)
                };
                out.push(&rig, reason);
            } else if let Some(p) = &t.preset {
                if let Err(e) = self.preset_fits(lib, t, p) {
                    out.note(e);
                }
            }
        }
        for (name, v) in self.personas.iter().map(|(n, v)| (format!("persona {n}"), v)).chain(
            self.moods.iter().map(|(n, v)| (format!("mood {n}"), v)),
        ) {
            for (track, p) in &v.presets {
                let fits = self.track(track).and_then(|t| self.preset_fits(lib, t, p));
                if let Err(e) = fits {
                    out.push(&name, format!("{e:#}"));
                }
            }
            for path in v.values.keys() {
                if let Err(e) = self.value_input(lib, path) {
                    out.push(&name, e);
                }
            }
        }
        for r in &self.routes {
            let at = format!("route {} → {}", r.from, r.to);
            for (end, is_to) in [(&r.from, false), (&r.to, true)] {
                if let Err(e) = self.route_end(end, is_to) {
                    out.push(&at, e);
                }
            }
        }
        for e in self.extends_problems() {
            out.push(&rig, e);
        }
        if let Err(e) = self.check_policy(lib) {
            out.note(e);
        }
        // a far world node (#432) brings in what is outside the rig: naming the rig itself is a cable's job
        let context = address::Context { own: address::Place::of_subject(&self.subject) };
        for (track, node, a) in self.far_world_nodes(lib) {
            let at = format!("world node '{node}' (track {track})");
            match address::resolve(&a, &context, address::Reach::Wide) {
                Ok(r) if r.is_far() => {}
                Ok(_) => out.push(at, format!("'{a}' names this rig itself – inside the rig a cable joins the ports; a world node brings in what is outside")),
                Err(e) => out.push(at, e),
            }
        }
        out.into_result()
    }

    /// a persona's or mood's value path: `<track>:<node>.<port>`, a control input of the track's instrument, or a code
    /// rig's `policy:<param>`
    fn value_input(&self, lib: &Library, path: &str) -> Result<(), String> {
        let leaf = Address::leaf(path).map_err(|e| format!("'{path}': {e}"))?;
        match leaf {
            Leaf::Port { track: Some(track), node, port } => {
                let t = self.track(&track).map_err(|e| format!("{e:#}"))?;
                lib.instrument_for(t).and_then(|i| i.control_input(&format!("{node}.{port}"))).map(|_| ()).map_err(|e| format!("{e:#}"))
            }
            Leaf::Policy(name) if self.policy.is_some() => self.policy_param(lib, &name).map_err(|e| format!("{e:#}")),
            Leaf::Policy(_) => Err(format!("'{path}': no track 'policy' and no policy in this rig")),
            _ => Err(format!("'{path}' is not <track>:<node>.<port>")),
        }
    }

    /// a route's end: a relative address of a port – a track's node's, the being's (`to` only), a code rig's policy's –
    /// or a port of a rig this one carries (`spot:<spot>/<track>:<node>.<port>`, #1226 U6)
    pub(crate) fn route_end(&self, end: &str, is_to: bool) -> Result<(), String> {
        let a = Address::parse(end).map_err(|e| format!("'{end}': {e}"))?;
        // #1226 U6: a carrier's route reaches a part it carries, at one of its body's spots – the part's own compiled
        // node and port (`spot:bottom/voice:voice.cv`). The part's nodes are its own to name, so they are checked when it
        // plays (flatten, `Graph::build`), not here; the spot is this rig's to check.
        if let Some(spot) = part_spot(&a) {
            if !matches!(a.leaf, Leaf::Port { track: Some(_), .. }) {
                return Err(format!("'{end}': a route into a part is spot:<spot>/<track>:<node>.<port>"));
            }
            return self.attached.iter().any(|x| x.spot == spot)
                .then_some(())
                .ok_or_else(|| format!("'{end}': no rig is carried at '{spot}' (a route into a part names a spot this rig carries)"));
        }
        if !a.is_relative() {
            return Err(format!("'{end}' leaves the rig – a rig's cable stays relative, the absolute address sits on a world node"));
        }
        match a.leaf {
            Leaf::Port { track: Some(t), .. } => self.track(&t).map(|_| ()).map_err(|e| format!("{e:#}")),
            Leaf::Port { track: None, .. } => Err(format!("'{end}' has no track – a route end is <track>:<node>.<port>")),
            Leaf::Being(_) if is_to => Ok(()),
            Leaf::Being(_) => Err(format!("'{end}': the being's look is a target only")),
            Leaf::Source(..) if !is_to => Ok(()),
            Leaf::Source(..) => Err(format!("'{end}': a source only, nothing can feed it")),
            Leaf::Policy(_) if self.policy.is_some() => Ok(()),
            Leaf::Policy(_) => Err(format!("'{end}': no track 'policy' and no policy in this rig")),
            Leaf::Member { track, member } if member == address::OPEN && is_to => self.track(&track).map(|_| ()).map_err(|e| format!("{e:#}")),
            Leaf::Member { member, .. } if member == address::OPEN => Err(format!("'{end}': a track's gates are a target only")),
            Leaf::Member { .. } | Leaf::State(_) => Err(format!("'{end}' is not a port – a route joins ports (<track>:<node>.<port>)")),
            Leaf::Spot(_) => Err(format!("'{end}' is a spot, a position on the model – a route joins ports (<track>:<node>.<port>)")),
        }
    }

    /// the world nodes of the rig's instruments whose source is far (#432): (track, node id, its address)
    pub fn far_world_nodes(&self, lib: &Library) -> Vec<(String, String, Address)> {
        let mut out = Vec::new();
        for t in &self.tracks {
            let Ok(i) = lib.instrument_for(t) else { continue };
            for n in i.nodes.iter().filter(|n| n.kind == crate::graph::Kind::World.name()) {
                if let Ok(World { source: Source::Far(a), .. }) = World::read(&n.id, &n.params) {
                    out.push((t.id.clone(), n.id.clone(), a));
                }
            }
        }
        out
    }

    /// A stick's address → the knob slot it turns (`<track>:<node>.<port>` → `<track>_<node>.<port>`, `policy:<param>` →
    /// `policy.<param>`); whether the slot is one of the rig's knobs is `Bundle::play`'s check.
    pub fn stick_slot(&self, stick: &str) -> Result<String> {
        let leaf = Address::leaf(stick).map_err(|e| anyhow::anyhow!("rig {}: stick '{stick}': {e}", self.subject))?;
        match &leaf {
            Leaf::Port { track: Some(_), .. } | Leaf::Policy(_) => Ok(leaf.slot().expect("a port has a slot")),
            _ => bail!("rig {}: stick '{stick}' names no track – a stick is <track>:<node>.<port> or policy:<param>", self.subject),
        }
    }

    fn track(&self, id: &str) -> Result<&Track> {
        match self.tracks.iter().find(|t| t.id == id) {
            Some(t) => Ok(t),
            None => bail!("rig {}: no track '{id}'", self.subject),
        }
    }

    fn preset_fits(&self, lib: &Library, t: &Track, preset: &str) -> Result<()> {
        let Some(p) = lib.presets_for(t, preset)?.presets.get(preset) else { bail!("rig {}: unknown preset \"{preset}\"", self.subject) };
        if p.instrument != t.instrument {
            bail!("rig {}: track '{}' plays '{}', preset '{preset}' is for '{}'", self.subject, t.id, t.instrument, p.instrument);
        }
        Ok(())
    }

    /// Every unmuted track patched for `persona` and `mood`: the track's preset ← the persona's ← the mood's (the last
    /// one named wins), folded through its lineage, then the persona's and the mood's single values on top.
    pub fn play(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>) -> Result<Vec<TrackPatch>> {
        self.play_with(lib, persona, mood, &BTreeMap::new())
    }

    /// `play` with presets chosen per track (`chosen`: track → preset – a code rig's `@preset` outputs, #410): a choice
    /// wins over the tables. A code rig's owned inputs (a `set` / `mul` target's) lose their preset values (policy.rs).
    pub fn play_with(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>) -> Result<Vec<TrackPatch>> {
        let (tracks, _, problems) = self.play_member(lib, persona, mood, chosen, &MemberLayers::default())?;
        problems.into_result()?;
        Ok(tracks)
    }

    /// `play_with` under a member's layers (#1164 – a scene's holder: its rig preset's values, then its numbers, applied
    /// over the variants, through the same per-value check): the policy's owned inputs drop their member values with a
    /// `PolicyOwned` entry, a key naming a control the rig no longer has reports `Missing` – a holder's number naming
    /// no node of the rig is a refusal, not an entry (a rig preset's is only reported). Returns the tracks, the
    /// member-level entries of the keys no playing track claims, and the refusals the caller raises in its own order
    /// (flattened: after its "every track is muted", like the writes it replaced).
    pub(crate) fn play_member(&self, lib: &Library, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>, member: &MemberLayers) -> Result<(Vec<TrackPatch>, Vec<ApplyEntry>, Problems)> {
        lib.register_modules();
        let variants = self.variants(persona, mood);
        let targets = self.targets(lib)?;
        let mut claimed = std::collections::BTreeSet::new();
        let mut member_problems = Problems::default();
        let mut out = Vec::new();
        for t in self.tracks.iter().filter(|t| !t.mute) {
            let preset = chosen.get(&t.id).or_else(|| variants.iter().rev().find_map(|v| v.presets.get(&t.id))).or(t.preset.as_ref());
            let mut resolved = match preset {
                Some(p) => {
                    self.preset_fits(lib, t, p)?;
                    lib.presets_for(t, p)?.resolve(p)?
                }
                None => Resolved::bare(&t.instrument),
            };
            let mut report = Vec::new();
            for target in targets.iter().filter(|target| target.track == t.id && target.owns()) {
                let policy::Member::Input(path) = &target.member else { continue };
                if let Some(requested) = resolved.values.remove(path) {
                    report.push(ApplyEntry {
                        track: Some(t.id.clone()), path: path.clone(), requested,
                        reason: ApplyReason::PolicyOwned,
                        used: Some(AppliedValue::PolicyOutput { path: format!("policy.{}", target.output) }),
                        bounds: None,
                    });
                }
            }
            for v in &variants {
                for (path, value) in &v.values {
                    if let Ok(Leaf::Port { track: Some(track), node, port }) = Address::leaf(path) {
                        if track == t.id {
                            resolved.values.insert(format!("{node}.{port}"), *value);
                        }
                    }
                }
            }
            let instrument = lib.instrument_for(t)?;
            // the member's layers, in order – the rig preset's values, then the holder's numbers: each wins over what
            // plays before it, through the same rules a preset's own values meet (an input the policy owns reports
            // `PolicyOwned`, a control that is gone – or linked – reports `Missing`, never a new refusal)
            for (key, requested, strict) in member.layers() {
                let Ok(Leaf::Port { track: Some(track), node, port }) = Address::leaf(key) else { continue };
                if track != t.id {
                    continue;
                }
                let path = format!("{node}.{port}");
                if let Some(target) = targets.iter().find(|target| target.track == t.id && target.owns() && matches!(&target.member, policy::Member::Input(p) if *p == path)) {
                    claimed.insert(key.as_str());
                    report.push(ApplyEntry {
                        track: Some(t.id.clone()), path, requested,
                        reason: ApplyReason::PolicyOwned,
                        used: Some(AppliedValue::PolicyOutput { path: format!("policy.{}", target.output) }),
                        bounds: None,
                    });
                    continue;
                }
                let has_node = instrument.nodes.iter().any(|n| n.id == node);
                if strict && !has_node {
                    claimed.insert(key.as_str());
                    member_problems.push("", format!("value '{key}' names no node of the rig {}", self.subject));
                    continue;
                }
                // the inputs a link feeds, as `patch` will compute them (the preset's own re-routings counted)
                let linked = resolved.links.keys().any(|to| instrument::canonical(to) == instrument::canonical(&path))
                    || (instrument.links.iter().any(|l| instrument::canonical(&l.to) == instrument::canonical(&path)) && !resolved.unlink.contains(&instrument::canonical(&path)));
                if !has_node || instrument.control_input(&path).is_err() || linked {
                    claimed.insert(key.as_str());
                    report.push(ApplyEntry {
                        track: Some(t.id.clone()), path, requested,
                        reason: ApplyReason::Missing,
                        used: None,
                        bounds: None,
                    });
                    continue;
                }
                claimed.insert(key.as_str());
                resolved.values.insert(path, requested);
            }
            for (path, &requested) in &resolved.values {
                if let Some(entry) = Self::apply_entry(&t.id, instrument, path, requested)? {
                    report.push(entry);
                }
            }
            let patch = instrument.patch(&resolved).with_context(|| format!("track '{}'", t.id))?;
            out.push(TrackPatch { track: t.id.clone(), preset: preset.cloned(), patch, report });
        }
        // a member key no playing track claims (its track muted or not the rig's): a holder's number names no node of
        // the rig – resolve's refusal; a rig preset's names a control the rig lost – `Missing`
        let mut member_report = Vec::new();
        for (key, requested, strict) in member.layers() {
            if claimed.contains(key.as_str()) {
                continue;
            }
            let Ok(Leaf::Port { track: Some(track), node, port }) = Address::leaf(key) else { continue };
            if strict {
                member_problems.push("", if self.tracks.iter().any(|t| t.id == track && t.mute) { format!("value '{key}' names a muted track of the rig {}", self.subject) } else { format!("value '{key}' names no node of the rig {}", self.subject) });
            } else {
                member_report.push(ApplyEntry {
                    track: Some(track), path: format!("{node}.{port}"), requested,
                    reason: ApplyReason::Missing,
                    used: None,
                    bounds: None,
                });
            }
        }
        Ok((out, member_report, member_problems))
    }

    /// One resolved preset value checked against its control input's spec: a Module input goes through the module's
    /// canonical `accept`, a builtin's value is used raw; an out-of-range request lands as one `ApplyEntry`
    /// naming what is actually used. A non-finite request and a Module port without a range spec report nothing.
    fn apply_entry(track: &str, instrument: &Instrument, path: &str, requested: f32) -> Result<Option<ApplyEntry>> {
        let kind = instrument.control_input(path)?;
        if !requested.is_finite() { return Ok(None); }
        let (_, port) = address::node_port(path);
        let spec = crate::params::spec(kind, port);
        let used = match kind {
            crate::graph::Kind::Module(module) => {
                if !module.spec().ranges.iter().any(|r| r.0 == port) { return Ok(None); }
                deck_module::params::accept(&deck_module::params::ParamInfo {
                    min: spec.min, max: spec.max, default: spec.default,
                }, spec.default, requested)
            }
            _ => requested,
        };
        if !(spec.min..=spec.max).contains(&requested) {
            return Ok(Some(ApplyEntry {
                track: Some(track.to_string()), path: path.to_string(), requested,
                reason: ApplyReason::OutOfRange,
                used: Some(AppliedValue::Scalar { value: used }),
                bounds: Some([spec.min, spec.max]),
            }));
        }
        Ok(None)
    }

    /// the persona's and the mood's variants, in the order they apply
    fn variants(&self, persona: Option<&str>, mood: Option<&str>) -> Vec<&Variant> {
        [persona.and_then(|p| self.personas.get(p)), mood.and_then(|m| self.moods.get(m))].into_iter().flatten().collect()
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod event_tests;

#[cfg(test)]
mod sensor_tests;
