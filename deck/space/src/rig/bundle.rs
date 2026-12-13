//! What a page or a deck gets for one character (research/INSTRUMENTS.md §6, §7 step 2): the rig with every instrument
//! and preset it names (ancestors included) – scene-content's answer, or a core set's TOML (`CORE`) – and what playing
//! it hands the page: the flattened scene (TOML, a stage scene; nodes and links for the wire graph), the being's
//! character, the knobs (each exposed parameter with its range, curve, label and current value – shared/live-deck's
//! `Spec`), which preset each track plays, and the scene lowered for the browser's engine (engine.rs). deck/space-web's
//! `rig_play` is this behind wasm-bindgen; the page calls it again on a mood change and applies what differs.
use super::{Instrument, Library, Preset, Rig, Text, Track};
use crate::graph::{Graph, Kind, PortType};
use crate::params::{self, Curve};
use super::address::node_port as split_ref;
use crate::scene::{LinkDef, NodeDef, Scene, SILENT_SCENE};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The core rigs a deck carries without an account (#191 "core"): subject → the bundle's TOML (deck/native/rigs/).
pub const CORE: [(&str, &str); 3] = [
    ("character.default", include_str!("../../../native/rigs/default.toml")),
    ("character.catpope", include_str!("../../../native/rigs/catpope.toml")),
    ("item.incense_burner", include_str!("../../../native/rigs/incense_burner.toml")),
];

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub rig: Rig,
    #[serde(default, rename = "instrument")]
    pub instruments: Vec<Instrument>,
    #[serde(default, rename = "preset")]
    pub presets: Vec<Preset>,
    /// the modules it plays: a code rig's policy (#408), a track's module (#430) – the `module:<id>` documents' descriptors
    #[serde(default, rename = "module", skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<deck_catalog::Descriptor>,
    /// the rig's presets (`rig-preset:<id>` documents): what a scene's holder may play it on
    #[serde(default, rename = "rig_preset", skip_serializing_if = "Vec::is_empty")]
    pub rig_presets: Vec<super::RigPreset>,
    #[serde(default, skip_serializing_if = "super::content::Scope::is_empty")]
    pub placements: super::content::Scope,
    /// #1164: the member layers this bundle plays under – a scene member's holder gives them (its rig preset, then its
    /// numbers) so the member's resolve and a replay of its rig apply the same values. Runtime only, never serialized.
    #[serde(skip)]
    pub(crate) member: super::MemberLayers,
}

/// A code rig's `@preset` target (#408): the policy's output (`policy.<out>`, streamed) chooses the track's preset by
/// its index into `choices` – the deck replays the rig with it (`Bundle::play_with`, #410).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PresetChoice {
    pub track: String,
    pub path: String,
    pub choices: Vec<String>,
}

/// A knob the page shows: an exposed parameter of the flattened scene (`<track>_<node>.<port>`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Knob {
    pub path: String,
    #[serde(skip_serializing_if = "Text::is_empty")]
    pub label: Text,
    pub min: f32,
    pub max: f32,
    /// the patched param, else the kind's default (params.rs)
    pub value: f32,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub log: bool,
}

/// a knob's label in `locale`, else English, else any (a rig's `expose` label map; the one order, #474)
pub fn pick_label<'a>(labels: &'a Text, locale: &str) -> Option<&'a str> {
    labels.get(locale).or_else(|| labels.get("en")).or_else(|| labels.values().next()).map(String::as_str)
}

impl Knob {
    /// its label in `locale`, else English, else any, else its path
    pub fn label_in(&self, locale: &str) -> &str {
        pick_label(&self.label, locale).unwrap_or(&self.path)
    }

    /// its range as a parameter (#369: value ↔ 0..1 on its curve, params.rs)
    pub fn spec(&self) -> crate::params::Spec {
        crate::params::Spec::knob(self.min, self.max, self.value, self.log)
    }
}

/// How a streamed path moves (#368, the deck stream's epsilon per kind – the relay client's `Values`, relay.rs): a knob's
/// input with its range, a control output, an audio output's peak, an LFO's shape.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Stream {
    Input([f32; 2]),
    Control,
    Audio,
    Shape,
}

impl Stream {
    /// how much a value must move before the stream sends it again: a thousandth of an input's range, 0.002 for control
    /// outputs (0–1 mostly; the tempo's counts move by whole beats anyway), 0.01 for an audio peak, half a shape
    pub fn epsilon(self) -> f32 {
        match self {
            Stream::Input([min, max]) => ((max - min).abs() * 1e-3).max(1e-5),
            Stream::Control => 2e-3,
            Stream::Audio => 0.01,
            Stream::Shape => 0.5,
        }
    }
}

/// What a mood's replay changes (#368): the values that moved – every knob and every numeric param the preset wrote,
/// shown or not – and whether the engine must load the new scene (another shape: nodes or links).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diff {
    pub values: Vec<(String, f32)>,
    pub reload: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TrackPlays {
    pub track: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preset: Option<String>,
}

/// The rig played: everything the page needs to build its sound, its wire graph and its knobs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Played {
    /// a stage scene (`[stage]`, `[[node]]`, `[[link]]`, `[being]`): the space node bare – the caller sets its set
    pub scene: String,
    pub nodes: Vec<NodeDef>,
    pub links: Vec<LinkDef>,
    /// the head's character (from `character.<id>[.<persona>]`), empty for an item's rig
    pub character: String,
    #[serde(skip)]
    pub(super) rig_subject: String,
    #[serde(skip)]
    pub(super) public_events: std::collections::BTreeSet<String>,
    pub knobs: Vec<Knob>,
    pub tracks: Vec<TrackPlays>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub report: Vec<super::ApplyEntry>,
    /// the corner sticks' pairs, `[[x, y], [x, y]]` (left, right) as knob paths: the rig's `sticks`, else its first four
    /// knobs in order ("" = no knob for that axis)
    pub sticks: [[String; 2]; 2],
    /// the same scene for the browser's sound engine (live-core) and the nodes it does not carry yet (engine.rs)
    pub engine: super::engine::Engine,
    /// #368: every path the deck streams (the being's hoses read them) – the knobs' inputs, the analyser's level and
    /// bass, a rig's sum (the mixer feeding `fft`) – in the knobs' order, then the outputs
    pub streamed: Vec<(String, Stream)>,
    /// #368: the knobs the being shows as buttons (its `expose` on the wire)
    pub expose: Vec<String>,
    /// a code rig's preset choices (#408): which policy output chooses which track's preset
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub presets: Vec<PresetChoice>,
    /// #410: the engine's inputs a code rig's `set` / `mul` target owns (`<track>_<node>.<port>`, a strip's `mixN.gainK`) –
    /// a replay's diff leaves them out: a base under such a link would sum with it (decision 2)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owned: Vec<String>,
    /// #433: where each of `links` is written (wiring.rs `Home`), one per link – the editor's, not the page's
    #[serde(skip)]
    pub homes: Vec<super::wiring::Home>,
    /// what plays less than written (#1226 U2): a carried part the lookup does not have, a part that does not play
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
    /// the tracks of the rigs this one carries (#1226 U9): they sound in the same scene, but they are the part's, so the
    /// carrier's canvas draws the part as one card instead of one box per carried track
    #[serde(skip)]
    pub(super) part_tracks: std::collections::BTreeSet<String>,
    #[serde(skip)]
    pub(super) authored_homes: Vec<Option<protocol::spore_network::Home>>,
    #[serde(skip)]
    pub(super) authored_faces: BTreeMap<String, super::spore_face::AuthoredFaces>,
    /// #1255: the canvas's wires from a sensor value to a knob as the deck's controls lines (`motion tilt.x lamp_knob.a`,
    /// `camera jaw.open lamp_knob.a`; controls.rs `sensor_line`): the rig writes them, the page and the deck load them
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub controls: String,
    #[serde(skip)]
    pub(super) sensor_routes: Vec<super::flatten::SensorRoute>,
}

/// The controls lines of a rig's sensor routes (#1255), one per route, in the rig's order.
fn sensor_controls(routes: &[super::flatten::SensorRoute]) -> String {
    routes.iter().filter_map(|r| crate::controls::sensor_line(&r.source, &r.path)).map(|line| line + "\n").collect()
}

/// A track's strip in the played scene: the mixer input that sets its level and the output that feeds it.
#[derive(Debug, Clone, PartialEq)]
pub struct Strip {
    pub track: String,
    /// the slot of its gain (`mix1.gain2`)
    pub gain: String,
    /// the slot of what feeds it (`voice_voice.out`)
    pub from: String,
    /// a code rig's policy owns the gain: no hand on it
    pub owned: bool,
}

impl Played {
    /// the tracks' strips (flatten's sum: a track's output into a `mixN`), in the rig's order
    pub fn strips(&self) -> Vec<Strip> {
        self.links
            .iter()
            .filter_map(|l| {
                let (node, port) = l.to.split_once('.')?;
                let k = port.strip_prefix("in")?;
                let n = node.strip_prefix("mix")?;
                if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let t = self.tracks.iter().find(|t| l.from.starts_with(&format!("{}_", t.track)))?;
                let gain = format!("{node}.gain{k}");
                Some(Strip { track: t.track.clone(), owned: self.owned.contains(&gain), gain, from: l.from.clone() })
            })
            .collect()
    }

    /// the slot of the rig's sum, what goes out
    pub fn sum(&self) -> Option<String> {
        self.links.iter().find(|l| l.to == "fft.in").map(|l| l.from.clone())
    }

    /// the facts a page needs beside the scene: what streams (the knobs' inputs, the analyser, a rig's sum) and what the
    /// being shows
    fn with_facts(mut self) -> Played {
        let mut streamed: Vec<(String, Stream)> = self.knobs.iter().map(|k| (k.path.clone(), Stream::Input([k.min, k.max]))).collect();
        if self.nodes.iter().any(|n| n.id == "fft") {
            streamed.extend(["fft.level", "fft.bass"].map(|p| (p.to_string(), Stream::Control)));
        }
        // a rig's sum: the last of the mixers Rig::flatten chains (`mix1`, `mix2` …) – it feeds `fft`
        if !self.tracks.is_empty() {
            if let Some(sum) = self.links.iter().find(|l| l.to == "fft.in").and_then(|l| l.from.strip_suffix(".out")) {
                if self.nodes.iter().any(|n| n.id == sum && n.kind == "mixer") {
                    streamed.push((format!("{sum}.out"), Stream::Audio));
                }
            }
        }
        // a code rig's preset choices: the deck reads them each frame (#410)
        streamed.extend(self.presets.iter().map(|c| (c.path.clone(), Stream::Control)));
        self.expose = self.knobs.iter().map(|k| k.path.clone()).collect();
        self.streamed = streamed;
        self
    }

    /// #368: where a knob's (or a preset's param's) value goes in the engine: live-core plays the scene as it is, so the
    /// path is the engine's – unless its node is one the browser's engine does not carry yet (`engine.page`), or none.
    pub fn target<'a>(&self, path: &'a str) -> Option<&'a str> {
        let node = path.rsplit_once('.').map_or(path, |(n, _)| n);
        let played = self.nodes.iter().any(|n| n.id == node) && !self.engine.page.iter().any(|n| n.id == node);
        played.then_some(path)
    }

    /// #467: what `path` (`node.param`, a knob's path) plays at before anything moved it: its knob's value, else its param
    pub fn value(&self, path: &str) -> Option<f32> {
        self.values().into_iter().find(|(p, _)| p == path).map(|(_, v)| v)
    }

    /// every numeric param of the nodes as `node.param`, then the knobs' values (a knob over a param wins)
    fn values(&self) -> Vec<(String, f32)> {
        let mut out: Vec<(String, f32)> = Vec::new();
        let mut put = |path: String, v: f32| match out.iter_mut().find(|(p, _)| *p == path) {
            Some(slot) => slot.1 = v,
            None => out.push((path, v)),
        };
        for n in &self.nodes {
            for (k, v) in &n.params {
                if let Some(x) = v.as_float().or_else(|| v.as_integer().map(|i| i as f64)) {
                    put(format!("{}.{k}", n.id), x as f32);
                }
            }
        }
        for k in &self.knobs {
            put(k.path.clone(), k.value);
        }
        out
    }

    /// #368: this scene → `to` (the same rig replayed for another mood): the values that moved and whether the engine
    /// loads the new scene – a node's id or kind, or a link (ends, scale, offset) that differ. An input a code rig's policy
    /// owns (`owned`, #410) is no value of the diff: its link is its only writer.
    pub fn diff(&self, to: &Played) -> Diff {
        let was = self.values();
        let values = to.values().into_iter().filter(|(p, v)| !to.owned.contains(p) && !was.iter().any(|(q, w)| q == p && w == v)).collect();
        let shape = |p: &Played| (p.nodes.iter().map(|n| (n.id.clone(), n.kind.clone())).collect::<Vec<_>>(), p.links.iter().map(|l| (l.from.clone(), l.to.clone(), l.scale, l.offset)).collect::<Vec<_>>());
        Diff { values, reload: shape(self) != shape(to) }
    }

    /// A deck's scene played as the page needs it (#360) – what the browser deck plays when its character has no rig: the
    /// scene as it is, live-core's part of it (`engine::lower`), its knobs the being's buttons (`params::shown`, the
    /// native deck's 3D buttons) on the nodes that part plays (a linked input's knob turns its base, the link's offset;
    /// an input no param or link drives is none), the sticks its first four knobs.
    pub fn scene(text: &str) -> Result<Played> {
        let scene = Scene::parse(text)?;
        let graph = Graph::build(&scene)?;
        let engine = super::engine::lower(&scene)?;
        let expose = scene.being_expose();
        let mut knobs = Vec::new();
        for (i, n) in graph.nodes.iter().enumerate().filter(|(_, n)| !engine.page.iter().any(|p| p.id == n.id)) {
            for (k, port) in n.kind.inputs().iter().enumerate() {
                if port.ty != PortType::Control || !params::shown(n.kind, &n.id, port.name, &expose) {
                    continue;
                }
                let spec = params::spec(n.kind, port.name);
                let value = graph.link_into(i, k).map_or_else(|| n.f32(port.name, spec.default), |l| l.offset);
                if value.is_finite() {
                    let log = spec.curve == Curve::Log;
                    knobs.push(Knob { path: format!("{}.{}", n.id, port.name), label: Text::new(), min: spec.min, max: spec.max, value, log });
                }
            }
        }
        let mut it = knobs.iter().map(|k| k.path.clone());
        let sticks = [[it.next().unwrap_or_default(), it.next().unwrap_or_default()], [it.next().unwrap_or_default(), it.next().unwrap_or_default()]];
        let character = scene.being_character();
        let played = Played { public_events: Default::default(), rig_subject: String::new(), scene: text.to_string(), nodes: scene.nodes, links: scene.links, character, knobs, tracks: Vec::new(), report: Vec::new(), sticks, engine, streamed: Vec::new(), expose: Vec::new(), presets: Vec::new(), owned: Vec::new(), homes: Vec::new(), notes: Vec::new(), part_tracks: Default::default(), authored_homes: Vec::new(), authored_faces: BTreeMap::new(), controls: String::new(), sensor_routes: Vec::new() };
        Ok(played.with_facts())
    }

    /// The deck's own scene (#425): what plays when no rig does – the being in its space, no audio graph at all, so
    /// no sound (owner 2026-11-08: "eine figur ohne rig, sollte nicht klingen"). Every deck has it from here (native,
    /// browser, headless: `Deck::new`), never a copy.
    pub fn silent() -> Result<Played> {
        Played::scene(SILENT_SCENE)
    }
}

/// the scene document as TOML (scene.rs's form, so deck-native and live-core read it)
#[derive(Serialize)]
struct SceneDoc<'a> {
    stage: StageDoc<'a>,
    node: &'a [NodeDef],
    link: &'a [LinkDef],
    being: BeingDoc<'a>,
}

#[derive(Serialize)]
struct StageDoc<'a> {
    name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    background: Option<&'a deck_catalog::Background>,
}

#[derive(Serialize)]
struct BeingDoc<'a> {
    #[serde(skip_serializing_if = "str::is_empty")]
    character: &'a str,
    expose: Vec<&'a str>,
}

/// What a track's preset is for presentation (#1144): listed in the bundle's presets, or held but unlisted (a pin
/// kept an older version whose bare id is no longer served). The pin's own version and bundle receipt say what it
/// is – also when the bare id still lists (another track may load the newest) –; nothing newer or older is claimed.
#[derive(Debug, Clone, PartialEq)]
pub struct HeldPreset {
    pub id: String,
    /// the document's own name when the stored or listed copy carries one, else the id
    pub name: String,
    /// in `Bundle.presets` – the caller then finds its place in the list itself
    pub listed: bool,
    /// the pin's exact version, when the placement holds one (listed or not)
    pub version: Option<String>,
    /// the factory bundle the pinned copy shipped in, when the stored copy or the pin records one
    pub bundle_version: Option<String>,
}

/// the holder a rig with no track yet stands at on its own stage
pub const STAND: &str = "stand";

impl Bundle {
    /// the core rig of `subject` (`character.<id>` / `item.<id>`), if the deck carries one
    pub fn core(subject: &str) -> Option<Result<Bundle>> {
        let (_, text) = CORE.iter().find(|(s, _)| *s == subject)?;
        Some(toml::from_str(text).with_context(|| format!("the core rig {subject}")))
    }

    /// A rig for `subject` with nothing in it yet: what an editor opens for a character without a rig, silent until a
    /// track is added
    pub fn empty(subject: &str) -> Bundle {
        let rig = Rig { subject: subject.to_string(), extends: None, off: Vec::new(), tracks: Vec::new(), routes: Vec::new(), personas: BTreeMap::new(), moods: BTreeMap::new(), rights: Default::default(), sticks: None, policy: None, background: None, body: None, attached: Vec::new(), spore_faces: BTreeMap::new(), spore_groups: Vec::new(), spore_results: BTreeMap::new(), loaded_preset: None };
        Bundle { rig, instruments: Vec::new(), presets: Vec::new(), modules: Vec::new(), rig_presets: Vec::new(), placements: Default::default(), member: Default::default() }
    }

    /// How a rig with no track yet shows its character on the stage: its 2D picture (a card) – none is drawn for a
    /// rig that has tracks (its being is its graph) or one that is no character's.
    // TODO(#491): the default character rig's 3D model before the picture, once there is one
    pub fn stands_as(&self) -> Option<crate::cast::Form> {
        let c = self.rig.subject.strip_prefix("character.")?;
        (self.rig.tracks.is_empty() && !c.is_empty()).then_some(crate::cast::Form::Card)
    }

    /// `core` as JSON – the wasm boundary's form; empty when the deck carries none
    pub fn core_json(subject: &str) -> Result<String> {
        match Bundle::core(subject) {
            Some(b) => Ok(serde_json::to_string(&b?)?),
            None => Ok(String::new()),
        }
    }

    pub fn parse_json(text: &str) -> Result<Bundle> {
        serde_json::from_str(text).context("the rig bundle is not valid JSON for a bundle")
    }

    pub fn library(&self) -> Library {
        let mut library = Library::new(self.instruments.clone(), self.presets.clone()).with_modules(self.modules.clone());
        self.placements.bind(&mut library);
        library
    }

    /// The instrument preset `track` plays on, for the inspector's PRESET line (#1144): the listed document names
    /// it; a pin adds its exact version and the bundle receipt from the placement's stored copy (or the pin's own),
    /// listed or not – a pinned older one never claims the catalog's newest.
    pub fn held_preset(&self, track: &Track) -> Option<HeldPreset> {
        let id = track.preset.as_ref()?;
        let pin = track.preset_pin.as_ref();
        // the placement holds it under id@version (or, round 1's form, its bare id) – the exact copy or nothing
        let stored = pin.and_then(|pin| self.placements.presets.get(&pin.key()).or_else(|| self.placements.presets.get(&pin.id))).filter(|s| pin.is_some_and(|p| s.id == p.id && s.version == p.version));
        let named = |data: &serde_json::Value| data["name"].get("en").or_else(|| data["name"].as_object()?.values().next()).and_then(|n| n.as_str()).map(String::from);
        Some(HeldPreset {
            id: stored.map(|s| s.id.clone()).unwrap_or_else(|| id.clone()),
            name: stored.and_then(|s| named(&s.data)).or_else(|| self.presets.iter().find(|p| &p.id == id).and_then(|p| p.name.get("en").or_else(|| p.name.values().next()).cloned())).unwrap_or_else(|| id.clone()),
            listed: self.presets.iter().any(|p| &p.id == id),
            version: pin.map(|p| p.version.clone()),
            bundle_version: stored.and_then(|s| s.bundle_version.clone()).or_else(|| pin.and_then(|p| p.bundle_version.clone())),
        })
    }

    /// The working state of `track` as an instrument preset sees it: what its own preset resolves to in these documents (a
    /// pinned one's exact copy), without one its instrument's own values; no mood's or persona's variant, policy or live layer.
    pub fn track_snapshot(&self, track: &str) -> Result<super::Resolved> {
        let t = self.rig.track(track)?;
        match &t.preset {
            Some(id) => self.library().presets_for(t, id)?.resolve(id),
            None => Ok(super::Resolved { values: self.library().instrument_for(t)?.own_values(), ..super::Resolved::bare(&t.instrument) }),
        }
    }

    /// Whether `track`, on no preset, left its instrument's own values as `saved` (the catalog's) has them. None: it plays a
    /// preset, or a pinned instrument (never edited).
    pub fn own_dirty(&self, track: &str, saved: &super::Instrument) -> Option<bool> {
        let t = self.rig.track(track).ok().filter(|t| t.preset.is_none() && t.instrument_pin.is_none() && t.instrument == saved.id)?;
        let then = super::Resolved { values: saved.own_values(), ..super::Resolved::bare(&t.instrument) };
        Some(self.track_snapshot(track).ok()?.dirty(&then))
    }

    /// `track`'s own values as a new root preset `id`: every exposed knob, and what else differs from `saved` (the catalog's
    /// instrument). Needs the instrument's `derive` right for how it is held.
    pub fn own_preset(&self, track: &str, id: &str, held: super::Hold, saved: &super::Instrument) -> Result<super::Preset> {
        let t = self.rig.track(track)?;
        anyhow::ensure!(t.preset.is_none(), "track '{track}' plays a preset, not its instrument's own values");
        let lib = self.library();
        let i = lib.instrument_for(t)?;
        anyhow::ensure!(i.rights.allows(held, super::Right::Derive), "instrument '{}' held {held:?} may not be derived from", i.id);
        let then = if t.instrument_pin.is_some() { i.own_values() } else { saved.own_values() };
        let shown = |k: &str| i.expose.iter().any(|e| super::instrument::canonical(&e.path) == k);
        let values = i.own_values().into_iter().filter(|(k, v)| shown(k) || then.get(k) != Some(v)).collect();
        Ok(super::Preset { id: id.to_string(), instrument: i.id.clone(), parent: None, name: Text::new(), tags: vec![], values, unlink: vec![], links: vec![], mappings: vec![], rights: i.rights.clone() })
    }

    /// `track`'s pinned preset as a new one `id` that stands alone: all that its exact copy and that copy's parents say, so
    /// nothing the newest of them change reaches it. Needs the pinned preset's `copy` right for how it is held.
    pub fn pinned_copy(&self, track: &str, id: &str) -> Result<super::Preset> {
        use super::Hold;
        let t = self.rig.track(track)?;
        let from = t.preset.as_deref().filter(|_| t.preset_pin.is_some()).with_context(|| format!("track '{track}' plays no pinned preset"))?;
        let lib = self.library();
        let book = lib.presets_for(t, from)?;
        let p = book.get(from)?;
        let held = if self.held_preset(t).is_some_and(|h| h.bundle_version.is_some()) { Hold::Core } else { Hold::Owned };
        anyhow::ensure!(p.rights.allows(held, super::Right::Copy), "preset '{from}' held {held:?} may not be copied");
        let now = book.resolve(from)?;
        Ok(super::Preset {
            id: id.to_string(),
            instrument: now.instrument,
            parent: None,
            name: Text::new(),
            tags: p.tags.clone(),
            values: now.values,
            unlink: now.unlink.into_iter().collect(),
            links: now.links.into_values().collect(),
            mappings: now.mappings.into_values().collect(),
            rights: p.rights.clone(),
        })
    }

    /// `track`'s instrument with its own values back as `saved` (the catalog's) has them; `alone`: only when no other track
    /// plays it. A pinned one has nothing to take back.
    pub fn own_values_back(&self, track: &str, saved: &super::Instrument, alone: bool) -> Bundle {
        let mut next = self.clone();
        let plays = |t: &&Track| t.instrument == saved.id && t.instrument_pin.is_none();
        let mine = self.rig.tracks.iter().filter(plays).any(|t| t.id == track);
        if mine && !(alone && self.rig.tracks.iter().filter(plays).count() > 1) {
            next.instruments.iter_mut().filter(|i| i.id == saved.id).for_each(|i| *i = i.with_values_of(saved));
        }
        next
    }

    /// Whether `track` left its preset as `saved` (the catalog's) has it. None: nothing to compare – no preset on it, a
    /// pinned one (never edited), or one `saved` has not got.
    pub fn track_dirty(&self, track: &str, saved: &super::PresetBook) -> Option<bool> {
        let t = self.rig.track(track).ok()?;
        let id = t.preset.as_ref().filter(|_| t.preset_pin.is_none())?;
        Some(self.track_snapshot(track).ok()?.dirty(&saved.resolve(id).ok()?))
    }

    /// `track` on the preset `id` as `saved` (the catalog's) has it: the preset and what it derives from take the saved
    /// documents' place in the bundle, so picking the one already on takes its turns back. A parent another track plays
    /// keeps that track's turns. A pin on `id` stays: its exact copy has nothing to take back.
    pub fn preset_picked(&self, track: &str, id: &str, saved: &super::PresetBook) -> Result<Bundle, String> {
        let t = self.rig.track(track).map_err(|e| format!("{e:#}"))?;
        let mut next = self.clone();
        if t.preset_pin.is_none() || t.preset.as_deref() != Some(id) {
            for p in saved.lineage(id).map_err(|e| format!("{e:#}"))? {
                let played = p.id != id && self.rig.tracks.iter().any(|o| o.id != track && o.preset_pin.is_none() && o.preset.as_ref() == Some(&p.id));
                match next.presets.iter_mut().find(|q| q.id == p.id) {
                    Some(_) if played => {}
                    Some(q) => *q = p.clone(),
                    None => next.presets.push(p.clone()),
                }
            }
        }
        next.track_set(&super::edit::Op::SetTrack { id: track.to_string(), instrument: None, preset: Some(id.to_string()), gain: None, pan: None, mute: None })
    }

    /// the background it plays with: its rig's, else its modules' first
    pub fn background(&self) -> Option<&deck_catalog::Background> {
        deck_catalog::background::resolve(None, None, self.rig.background.as_ref(), self.modules.iter().find_map(|d| d.background.as_ref()))
    }

    fn authored_wire_home<'a>(&self, lib: &Library, home: &'a super::wiring::Home, link: &LinkDef, next_link: &mut BTreeMap<&'a str, usize>) -> Option<protocol::spore_network::Home> {
        use super::{flatten::prefixed, wiring::Home};
        let (doc, path) = match home {
            Home::Route { index } => (format!("rig:{}", self.rig.subject), format!("/route/{index}")),
            Home::Instrument { track } => {
                let t = self.rig.tracks.iter().find(|t| &t.id == track)?;
                let instrument = lib.instrument_for(t).ok()?;
                let next = next_link.entry(track.as_str()).or_default();
                let (index, _) = instrument.links.iter().enumerate().skip(*next).find(|(_, edge)| {
                    prefixed(track, &edge.from) == link.from && prefixed(track, &edge.to) == link.to
                        && edge.scale == link.scale && edge.offset == link.offset && edge.map == link.map
                })?;
                *next = index + 1;
                (format!("instrument:{}", instrument.id), format!("/link/{index}"))
            }
            Home::Preset { .. } | Home::Compiled | Home::Bound => return None,
        };
        Some(protocol::spore_network::Home { doc, path })
    }

    pub fn play(&self, persona: Option<&str>, mood: Option<&str>) -> Result<Played> {
        self.play_parts(persona, mood, &super::no_parts)
    }

    /// `play` with where the rigs it carries come from (`Parts`, body.rs `Attached`, #1226 U2)
    pub fn play_parts(&self, persona: Option<&str>, mood: Option<&str>, parts: super::Parts) -> Result<Played> {
        self.play_with_parts(persona, mood, &BTreeMap::new(), parts)
    }

    /// `play` with presets chosen per track (track → preset: a code rig's `@preset` outputs, the deck's replay #410)
    pub fn play_with(&self, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>) -> Result<Played> {
        self.play_with_parts(persona, mood, chosen, &super::no_parts)
    }

    /// `play_with` with the carried parts (#1226 U2)
    pub fn play_with_parts(&self, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>, parts: super::Parts) -> Result<Played> {
        self.play_member_parts(persona, mood, chosen, &self.member, parts)
    }

    /// `play_with` with a member's layers (the bundle's own or a scene member's) and the carried parts (#1164, #1226 U2)
    pub(crate) fn play_member_parts(&self, persona: Option<&str>, mood: Option<&str>, chosen: &BTreeMap<String, String>, member: &super::MemberLayers, parts: super::Parts) -> Result<Played> {
        if self.rig.extends.is_some() {
            let expanded = self.extended()?;
            let mut played = expanded.play_member_parts(persona, mood, chosen, member, parts)?;
            let inherited = expanded.rig.routes.len() - self.rig.routes.len();
            for (home, authored) in played.homes.iter().zip(&mut played.authored_homes) {
                if let super::wiring::Home::Route { index } = home {
                    *authored = index.checked_sub(inherited).map(|index| protocol::spore_network::Home {
                        doc: format!("rig:{}", self.rig.subject),
                        path: format!("/route/{index}"),
                    });
                }
            }
            return Ok(played);
        }
        let lib = self.library();
        let character = self
            .rig
            .subject
            .strip_prefix("character.")
            .map(|c| c.split('.').next().unwrap_or(c).to_string())
            .unwrap_or_default();
        // a carrier with no track of its own still plays the parts it carries (#1226 U2); no track and no part is the
        // silent scene (#425)
        if self.rig.tracks.is_empty() && self.rig.attached.is_empty() {
            self.rig.check(&lib)?;
            let text = match self.stands_as() {
                Some(crate::cast::Form::Card) => {
                    let who = toml::Value::String(format!("character:{character}"));
                    let c = toml::Value::String(character);
                    format!("{SILENT_SCENE}\n[[node]]\nid = \"{STAND}_look\"\nkind = \"look\"\nholder = \"{STAND}\"\nwho = {who}\nbeing = {{ character = {c} }}\n\n[being]\ncharacter = {c}\n")
                }
                _ => SILENT_SCENE.to_string(),
            };
            return match self.background() {
                Some(b) => Played::scene(&Scene::with_background(&text, b)?),
                None => Played::scene(&text),
            };
        }
        // the rig's one play (#1166): the scene, its homes, the tracks' presets and the apply report together; a
        // carried part's play is folded in there (#1226 U2)
        let flat = self.rig.flattened_parts(&lib, persona, mood, chosen, member, parts)?;
        let mut scene = flat.scene;
        let homes = flat.homes;
        let notes = flat.notes;
        let sensor_routes = flat.sensor_routes;
        scene.stage.background = self.background().cloned();
        let report = flat.report;
        let part_tracks = flat.part_tracks;
        let tracks = flat.tracks.into_iter().map(|t| TrackPlays { track: t.track, preset: t.preset }).collect();
        let mut public_events = std::collections::BTreeSet::new();
        let mut knobs = Vec::new();
        for t in self.rig.tracks.iter().filter(|t| !t.mute) {
            let inst = lib.instrument_for(t)?;
            for e in &inst.expose {
                let (node, port) = split_ref(&e.path);
                let id = format!("{}_{node}", t.id);
                let n = scene.nodes.iter().find(|n| n.id == id).context("an exposed node is in the scene")?;
                let kind = Kind::parse(&n.kind).context("a checked kind")?;
                if inst.event_item(&e.path) {
                    public_events.insert(format!("{id}.{port}"));
                    continue;
                }
                let spec = params::spec(kind, port);
                let [min, max] = e.range.unwrap_or([spec.min, spec.max]);
                let v = n.params.get(port);
                let value = v
                    .and_then(|v| v.as_float().map(|f| f as f32).or_else(|| v.as_integer().map(|i| i as f32)))
                    .unwrap_or(spec.default);
                knobs.push(Knob {
                    path: format!("{id}.{port}"),
                    label: e.label.clone(),
                    min,
                    max,
                    value,
                    log: spec.curve == Curve::Log,
                });
            }
        }
        // a code rig's parameters are rig knobs too (`policy.<param>`, #408), and its preset choices are facts
        let (mut presets, mut owned) = (Vec::new(), Vec::new());
        if let Some((_, d)) = self.rig.policy_module(&lib)? {
            use super::policy::Member;
            let node = scene.nodes.iter().find(|n| n.id == super::policy::NODE).context("the policy node is in the scene")?;
            for p in d.params.iter().filter(|p| p.choices.is_empty()) {
                let value = node.params.get(p.name.as_ref()).and_then(|v| v.as_float()).map_or(p.default.unwrap_or(p.min), |f| f as f32);
                let label = if p.doc.is_empty() { Text::new() } else { Text::from([("en".to_string(), p.doc.to_string())]) };
                knobs.push(Knob { path: format!("{}.{}", super::policy::NODE, p.name), label, min: p.min, max: p.max, value, log: p.curve == deck_catalog::Curve::Log });
            }
            let strip = |track: &str| node.params.get(super::policy::GAIN_TABLE).and_then(|t| t.get(track)).and_then(|v| v.as_str()).map(String::from);
            for t in self.rig.targets(&lib)? {
                let owns = t.owns();
                match t.member {
                    Member::Preset(choices) => presets.push(PresetChoice { track: t.track, path: format!("{}.{}", super::policy::NODE, t.output), choices }),
                    Member::Input(path) if owns => owned.push(super::flatten::prefixed(&t.track, &path)),
                    Member::Gain if owns => owned.extend(strip(&t.track)),
                    _ => {}
                }
            }
        }
        // the sticks: the rig's addresses (#432) as the knob slots the page turns
        let sticks = match &self.rig.sticks {
            Some(pairs) => {
                let mut slots: [[String; 2]; 2] = Default::default();
                for (i, p) in pairs.iter().flatten().enumerate() {
                    if p.is_empty() {
                        continue;
                    }
                    let slot = self.rig.stick_slot(p)?;
                    if !knobs.iter().any(|k| k.path == slot) {
                        bail!("rig {}: stick '{p}' is not one of its knobs", self.rig.subject);
                    }
                    slots[i / 2][i % 2] = slot;
                }
                slots
            }
            None => {
                let mut it = knobs.iter().map(|k| k.path.clone());
                [[it.next().unwrap_or_default(), it.next().unwrap_or_default()], [it.next().unwrap_or_default(), it.next().unwrap_or_default()]]
            }
        };
        let doc = SceneDoc {
            stage: StageDoc { name: &self.rig.subject, background: self.background() },
            node: &scene.nodes,
            link: &scene.links,
            being: BeingDoc { character: &character, expose: knobs.iter().map(|k| k.path.as_str()).collect() },
        };
        let text = toml::to_string(&doc).context("writing the flattened scene")?;
        let engine = super::engine::lower(&scene)?;
        let mut next_link = BTreeMap::new();
        let authored_homes = homes.iter().zip(&scene.links).map(|(home, link)| self.authored_wire_home(&lib, home, link, &mut next_link)).collect();
        let played = Played { public_events, rig_subject: self.rig.subject.clone(), scene: text, nodes: scene.nodes, links: scene.links, character, knobs, tracks, report, sticks, engine, streamed: Vec::new(), expose: Vec::new(), presets, owned, homes, notes, part_tracks, authored_homes, authored_faces: self.rig.spore_faces.clone(), controls: sensor_controls(&sensor_routes), sensor_routes };
        Ok(played.with_facts())
    }

    /// `play` as JSON – the wasm boundary's form (`persona` / `mood` empty = none)
    pub fn play_json(bundle_json: &str, persona: &str, mood: &str) -> Result<String> {
        let none = |s: &str| (!s.is_empty()).then(|| s.to_string());
        let played = Bundle::parse_json(bundle_json)?.play(none(persona).as_deref(), none(mood).as_deref())?;
        Ok(serde_json::to_string(&played)?)
    }
}

#[cfg(test)]
mod held_tests {
    use super::*;
    use crate::rig::content::{Pin, Stored};

    /// #1144 UI3: a pinned preset whose bare id left the bundle's listing is still held – the line sees its pin's
    /// version and the bundle the stored copy shipped in, never the catalog's newest; listed and unpinned stay listed.
    #[test]
    fn a_pinned_preset_no_longer_listed_shows_its_own_version_and_bundle() {
        let mut b = Bundle::core("character.catpope").expect("the core rig").expect("it reads");
        let track = b.rig.tracks.iter().find(|t| t.id == "drone").expect("the drone track").clone();
        assert_eq!(track.preset.as_deref(), Some("drone.base"));

        // listed: the bundle's own document wins, no pin claims anything
        let held = b.held_preset(&track).expect("a preset is held");
        assert!(held.listed && held.version.is_none() && held.bundle_version.is_none());

        // pinned yet still listed (another track may load the newest of the same id): the pin's own version and
        // receipt travel with it, not the catalog's – and the listed flag stays true
        let mut listed_pin = b.clone();
        let pin = Pin { id: "drone.base".into(), version: "0123456789abcdef".into(), bundle_version: Some("1.4.0".into()) };
        listed_pin.rig.tracks.iter_mut().find(|t| t.id == "drone").unwrap().preset_pin = Some(pin.clone());
        listed_pin.placements.presets.insert(
            pin.key(),
            Stored { id: "drone.base".into(), version: "0123456789abcdef".into(), data: serde_json::json!({"id": "drone.base", "instrument": "drone", "name": {"en": "low drone"}}), bundle_version: Some("1.2.0".into()), wasm: None, modules: Default::default(), parent: None },
        );
        let drone = listed_pin.rig.tracks.iter().find(|t| t.id == "drone").unwrap();
        let held = listed_pin.held_preset(drone).expect("held");
        assert!(held.listed, "the bare id still lists");
        assert_eq!((held.version.as_deref(), held.bundle_version.as_deref()), (Some("0123456789abcdef"), Some("1.2.0")), "the pin's own version and the stored copy's receipt");
        assert_eq!(held.name, "low drone", "the stored copy's actual name where it has one");
        // a second track on the same preset without a pin still reads as the listed newest
        let voice = listed_pin.rig.tracks.iter_mut().find(|t| t.id == "voice").unwrap();
        voice.instrument = "drone".into();
        voice.preset = Some("drone.base".into());
        let voice = listed_pin.rig.tracks.iter().find(|t| t.id == "voice").unwrap().clone();
        let held = listed_pin.held_preset(&voice).expect("held");
        assert!(held.listed && held.version.is_none() && held.bundle_version.is_none(), "unpinned: nothing older or newer claimed");

        // the listing drops the bare id; the pin's exact copy sits in the placements under id@version
        b.presets.retain(|p| p.id != "drone.base");
        let mut pinned = b.clone();
        let pin = Pin { id: "drone.base".into(), version: "0123456789abcdef".into(), bundle_version: Some("1.4.0".into()) };
        pinned.rig.tracks.iter_mut().find(|t| t.id == "drone").unwrap().preset_pin = Some(pin.clone());
        let t = pinned.rig.tracks.iter().find(|t| t.id == "drone").unwrap();
        let held = pinned.held_preset(t).expect("still held");
        assert!(!held.listed, "the bare id is gone from the listing");
        assert_eq!(held.version.as_deref(), Some("0123456789abcdef"), "the pin's, not a guessed one");
        assert_eq!(held.bundle_version.as_deref(), Some("1.4.0"), "the pin's receipt when the copy lacks one");

        // the stored copy's own receipt wins over the pin's
        pinned.placements.presets.insert(
            pin.key(),
            Stored { id: "drone.base".into(), version: "0123456789abcdef".into(), data: serde_json::json!({"id": "drone.base", "instrument": "drone"}), bundle_version: Some("1.2.0".into()), wasm: None, modules: Default::default(), parent: None },
        );
        let held = pinned.held_preset(t).expect("still held");
        assert_eq!((held.id.as_str(), held.bundle_version.as_deref()), ("drone.base", Some("1.2.0")));

        // a stored copy of a different version does not speak for the pin
        pinned.placements.presets.insert(
            pin.key(),
            Stored { id: "drone.base".into(), version: "9999".into(), data: serde_json::json!({"id": "drone.base", "instrument": "drone"}), bundle_version: Some("9.9.9".into()), wasm: None, modules: Default::default(), parent: None },
        );
        assert_eq!(pinned.held_preset(t).unwrap().bundle_version.as_deref(), Some("1.4.0"), "the pin's receipt, not a mismatched copy's");

        // unlisted without a pin: held by its id alone, no version invented
        let t = b.rig.tracks.iter().find(|t| t.id == "drone").unwrap();
        let held = b.held_preset(t).expect("still held");
        assert!(!held.listed && held.version.is_none() && held.bundle_version.is_none());
    }

    #[test]
    fn a_tracks_snapshot_is_its_documents_and_dirty_against_the_saved_ones() {
        let b = Bundle::core("character.catpope").unwrap().unwrap();
        let saved = crate::rig::PresetBook::new(b.presets.clone());
        assert_eq!(b.track_dirty("drone", &saved), Some(false));
        let turned = b.value_set("drone", "drone.gain", 0.14).unwrap();
        assert_eq!(turned.track_snapshot("drone").unwrap().values["drone.gain"], 0.14);
        assert_eq!((turned.track_dirty("drone", &saved), turned.track_dirty("voice", &saved)), (Some(true), Some(false)));
        let near = crate::rig::PresetBook::new(b.value_set("drone", "drone.gain", 0.140_000_01).unwrap().presets);
        assert_eq!(turned.track_dirty("drone", &near), Some(false), "the same knob position");
        // a parent's turn is heard on the child
        let mut child = b.clone();
        child.rig.tracks.iter_mut().find(|t| t.id == "voice").unwrap().preset = Some("cathedral_voice.low".into());
        child.presets.iter_mut().find(|p| p.id == "cathedral_voice.base").unwrap().values.insert("voice.gain".into(), 0.2);
        assert_eq!(child.track_dirty("voice", &saved), Some(true));
        // a mood's variant is no part of it; no preset and an unknown one have nothing to compare with
        assert!(!b.track_snapshot("drone").unwrap().values.contains_key("drone.gain"), "sad sets it, the document does not");
        let mut bare = b.clone();
        bare.rig.tracks.iter_mut().find(|t| t.id == "drone").unwrap().preset = None;
        assert_eq!((bare.track_dirty("drone", &saved), b.track_dirty("drone", &crate::rig::PresetBook::default())), (None, None));
    }

    #[test]
    fn own_values_are_turned_saved_as_a_root_preset_and_taken_back() {
        let mut b = Bundle::core("character.catpope").unwrap().unwrap();
        b.rig.tracks.iter_mut().for_each(|t| t.preset = None);
        let i = b.instruments.iter().find(|i| i.id == "drone").unwrap().clone();
        assert_eq!(b.own_dirty("drone", &i), Some(false));
        let turned = b.value_set("drone", "drone.gain", 0.14).unwrap();
        assert_eq!((turned.own_dirty("drone", &i), turned.own_dirty("voice", &i)), (Some(true), None));
        let p = turned.own_preset("drone", "drone.mine", crate::rig::Hold::Core, &i).unwrap();
        assert_eq!((p.parent.as_ref(), p.values["drone.gain"]), (None, 0.14));
        let knob = |e: &crate::rig::Expose| !i.event_item(&e.path) && !i.links.iter().any(|l| l.to == e.path);
        assert!(i.expose.iter().filter(|e| knob(e)).all(|e| p.values.contains_key(&e.path)), "every exposed knob: {:?}", p.values);
        assert!(turned.own_preset("drone", "x", crate::rig::Hold::Lent, &i).is_err());

        // the preset plays what was heard on the instrument as the catalog has it
        let mut on = b.clone();
        on.presets.push(p);
        on.rig.tracks.iter_mut().find(|t| t.id == "drone").unwrap().preset = Some("drone.mine".into());
        assert_eq!(on.play(None, None).unwrap().value("drone_drone.gain"), turned.play(None, None).unwrap().value("drone_drone.gain"));

        assert_eq!(turned.own_values_back("drone", &i, true), b);
        let mut two = turned.clone();
        two.rig.tracks.push(crate::rig::Track { id: "second".into(), ..two.rig.tracks.iter().find(|t| t.id == "drone").unwrap().clone() });
        assert_eq!(two.own_values_back("drone", &i, true), two, "another track plays it");
        assert_eq!(two.own_values_back("drone", &i, false).instruments, b.instruments);
    }

    #[test]
    fn written_over_a_preset_keeps_its_identity_and_holds_what_is_heard() {
        let b = Bundle::core("character.catpope").unwrap().unwrap();
        let saved = crate::rig::PresetBook::new(b.presets.clone());
        let mut on = b.clone();
        on.rig.tracks.iter_mut().find(|t| t.id == "voice").unwrap().preset = Some("cathedral_voice.low".into());
        // a turn of its own, and one of its unsaved parent
        let mut turned = on.value_set("voice", "voice.index", 2.5).unwrap();
        turned.presets.iter_mut().find(|p| p.id == "cathedral_voice.base").unwrap().values.insert("voice.gain".into(), 0.2);
        let now = turned.track_snapshot("voice").unwrap();
        let working = turned.presets.iter().find(|p| p.id == "cathedral_voice.low").unwrap();
        let p = saved.overwritten(working, &now).unwrap();
        assert_eq!((&p.id, &p.parent, &p.name, &p.rights), (&working.id, &working.parent, &working.name, &working.rights));
        assert_eq!((p.values["voice.index"], p.values["voice.gain"]), (2.5, 0.2));
        let mut after = saved.clone();
        after.presets.insert(p.id.clone(), p);
        assert!(!now.dirty(&after.resolve("cathedral_voice.low").unwrap()), "on the saved parent it is what was heard");
    }

    #[test]
    fn a_picked_preset_is_the_saved_one_and_leaves_another_tracks_parent() {
        let b = Bundle::core("character.catpope").unwrap().unwrap();
        let saved = crate::rig::PresetBook::new(b.presets.clone());
        let of = |b: &Bundle, id: &str| b.presets.iter().find(|p| p.id == id).cloned();
        let turned = b.value_set("voice", "voice.gain", 0.2).unwrap();
        let mut rig_only = turned.clone();
        rig_only.presets.retain(|p| p.id != "cathedral_voice.low");
        let low = rig_only.preset_picked("voice", "cathedral_voice.low", &saved).unwrap();
        assert_eq!(of(&low, "cathedral_voice.low").as_ref(), saved.presets.get("cathedral_voice.low"), "one the rig did not name joins it");
        assert_eq!(low.track_dirty("voice", &saved), Some(false), "its parent's turns went with the pick");
        let mut two = turned.clone();
        two.rig.tracks.push(crate::rig::Track { id: "second".into(), ..two.rig.tracks[0].clone() });
        let low = two.preset_picked("second", "cathedral_voice.low", &saved).unwrap();
        assert_eq!(of(&low, "cathedral_voice.base"), of(&turned, "cathedral_voice.base"), "the first track keeps its turn");
        assert_eq!(low.track_dirty("second", &saved), Some(true), "and the second says it is heard there");
        assert!(b.preset_picked("voice", "gone", &saved).is_err());
    }

    /// #1166: `play_with` reads the rig's one play (`flatten`'s `Flattened`) – the same scene and homes the legacy
    /// `flatten_homes` projection gives, the tracks and report the play itself produced; no second `Rig::play_with`.
    #[test]
    fn play_with_reads_the_rigs_one_play() {
        let b = Bundle::core("character.catpope").expect("the core rig").expect("it reads");
        let lib = b.library();
        let chosen = BTreeMap::from([("voice".to_string(), "cathedral_voice.bright".to_string()), ("drone".to_string(), "drone.base".to_string())]);
        let played = b.play_with(None, None, &chosen).unwrap();
        let (scene, homes) = b.rig.flatten_homes(&lib, None, None, &chosen).unwrap();
        assert_eq!((played.nodes.as_slice(), played.links.as_slice()), (scene.nodes.as_slice(), scene.links.as_slice()), "the flattened scene");
        assert_eq!(played.homes, homes, "the links' homes, one each");
        // the report and the tracks' chosen presets of that same play – a direct `play_with` agrees
        let direct = b.rig.play_with(&lib, None, None, &chosen).unwrap();
        let chosen_tracks: Vec<(String, Option<String>)> = direct.iter().map(|t| (t.track.clone(), t.preset.clone())).collect();
        assert_eq!(played.tracks.iter().map(|t| (t.track.clone(), t.preset.clone())).collect::<Vec<_>>(), chosen_tracks, "the tracks the one play chose");
        assert_eq!(played.report, direct.iter().flat_map(|t| t.report.clone()).collect::<Vec<_>>(), "the one play's report");
        // a play that reports something hands every entry on in the tracks' order
        let mut hot = b.clone();
        hot.presets.push(crate::rig::Preset {
            id: "cathedral_voice.wild".into(),
            instrument: "cathedral_voice".into(),
            parent: Some("cathedral_voice.base".into()),
            name: Default::default(),
            tags: vec![],
            values: [("voice.index".to_string(), 99.0)].into(),
            unlink: vec![],
            links: vec![],
            mappings: vec![],
            rights: Default::default(),
        });
        let lib = hot.library();
        let chosen = BTreeMap::from([("voice".to_string(), "cathedral_voice.wild".to_string())]);
        let played = hot.play_with(None, None, &chosen).unwrap();
        let direct = hot.rig.play_with(&lib, None, None, &chosen).unwrap();
        assert_eq!(played.report, direct.iter().flat_map(|t| t.report.clone()).collect::<Vec<_>>());
        assert_eq!(played.report.len(), 1);
        assert_eq!(played.report[0].knob_path().as_deref(), Some("voice_voice.index"));
    }
}
