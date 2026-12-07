//! An instrument (#191, research/INSTRUMENTS.md §1): a patch of the scene's node graph – `[[node]]` + `[[link]]` in
//! scene.rs's forms, node ids local to the instrument – with one audio output (the track's `out`; none = a silent track of
//! event sources, #430) and the control inputs it shows (`expose`, the being's 3D buttons, the knobs, the mapping targets). `patch` applies a folded preset to it.
use super::address::node_port as split_ref;
use super::preset::{Mapping, Resolved};
use super::{Rights, Text};
use crate::graph::{Graph, Kind, PortType};
use crate::scene::{LinkDef, NodeDef, Scene};
use crate::world::{Source, World};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What an instrument is for – an Ableton track's role. A scene object's sound (#210) is an instrument too.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstrumentKind {
    Drum,
    Bass,
    Lead,
    Pad,
    Voice,
    Sampler,
    /// noise, field recordings, an object's hiss (the incense)
    Texture,
    /// an effect on a send / the master
    Fx,
}

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instrument {
    pub id: String,
    pub kind: InstrumentKind,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub name: Text,
    #[serde(rename = "node")]
    pub nodes: Vec<NodeDef>,
    #[serde(default, rename = "link", skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<LinkDef>,
    /// the track's output: an audio output `node.port` (a bare node = its `out`). None (#430): a silent track – a note
    /// source (a step sequencer, a world node) with no strip and no outlet, wired by event cables
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub out: Option<String>,
    /// the parameters it shows; empty = every control input
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expose: Vec<Expose>,
    #[serde(default)]
    pub rights: Rights,
}

/// A shown parameter: a control input `node.port`, its label, and a narrower range than params.rs's (optional).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Expose {
    pub path: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub label: Text,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[f32; 2]>,
}

/// An instrument with a preset applied: the nodes (values written as their params) and links to build, and the
/// mappings to bind. `graph()` checks it as a graph.
#[derive(Debug, Clone, PartialEq)]
pub struct Patch {
    pub nodes: Vec<NodeDef>,
    pub links: Vec<LinkDef>,
    /// the track's output; None = a silent track
    pub out: Option<String>,
    pub mappings: Vec<Mapping>,
    /// the inputs (`node.port`) whose link the preset added (#433: a cable's home is the preset, not the instrument)
    pub preset_links: std::collections::BTreeSet<String>,
}

/// Kinds a scene owns once (graph.rs's sinks + the clock): never inside an instrument – the rig / scene adds them.
pub(crate) const SCENE_ONLY: [Kind; 5] = [Kind::Screen, Kind::AudioOut, Kind::Tempo, Kind::Space, Kind::Outlet];

impl Patch {
    pub fn graph(&self) -> Result<Graph> {
        let mut scene = Scene::parse("")?;
        scene.nodes = self.nodes.clone();
        scene.links = self.links.clone();
        Graph::build(&scene)
    }

    /// a node's param as written (a preset's value lands here)
    pub fn value(&self, path: &str) -> Option<f32> {
        let (node, port) = split_ref(path);
        let v = self.nodes.iter().find(|n| n.id == node)?.params.get(port)?;
        v.as_float().map(|f| f as f32).or_else(|| v.as_integer().map(|i| i as f32))
    }
}

impl Instrument {
    /// The instrument checked on its own: a valid graph without scene-only kinds, `out` an audio output (without one it
    /// must be a silent track: something with an event output to cable), every exposed path a control input.
    pub fn check(&self) -> Result<Graph> {
        let unpatched =
            Patch { nodes: self.nodes.clone(), links: self.links.clone(), out: self.out.clone(), mappings: vec![], preset_links: Default::default() };
        let graph = unpatched.graph().with_context(|| format!("instrument {}", self.id))?;
        if let Some(n) = graph.nodes.iter().find(|n| SCENE_ONLY.contains(&n.kind)) {
            bail!("instrument {}: a {} node belongs to the scene, not to an instrument ({})", self.id, n.kind.name(), n.id);
        }
        match &self.out {
            Some(out) => {
                let (node, port) = split_ref(out);
                let ok = graph.nodes.iter().find(|n| n.id == node).and_then(|n| {
                    let i = n.kind.output(port)?;
                    (n.kind.outputs()[i].ty == PortType::Audio).then_some(())
                });
                if ok.is_none() {
                    bail!("instrument {}: out '{out}' is not an audio output", self.id);
                }
            }
            None => {
                if !graph.nodes.iter().any(|n| n.kind.outputs().iter().any(|p| p.ty == PortType::Event)) {
                    bail!("instrument {}: no `out` and no event output – a silent track sends events, this one has nothing to send", self.id);
                }
            }
        }
        for e in &self.expose {
            if self.event_item(&e.path) {
                if e.range.is_some() { bail!("An exposed event port has no numeric range: {}", e.path); }
            } else {
                self.control_input(&e.path)?;
            }
        }
        // an events node holds a patch (deck-events): it must build – known generators, edges, `out`, at most 4 knobs
        for n in graph.nodes.iter().filter(|n| n.kind == Kind::Events) {
            let mut names = deck_events::Names::new();
            let notes = deck_events::patch::NoteNames::new(&mut names);
            deck_events::patch::Patch::from_table(&n.params)
                .and_then(|p| p.build(notes, &mut names).map(|_| ()))
                .map_err(|e| anyhow::anyhow!("instrument {}: events node '{}': {e}", self.id, n.id))?;
        }
        Ok(graph)
    }

    pub(super) fn event_item(&self, path: &str) -> bool {
        let (node, port) = split_ref(path);
        self.nodes.iter().find(|n| n.id == node).and_then(|n| Kind::parse(&n.kind))
            .is_some_and(|k| k.inputs().iter().chain(k.outputs()).any(|p| p.name == port && p.ty == PortType::Event))
    }

    /// What the core says but does not refuse (#432): a far world node's address is valid, and it plays only while the
    /// deck it names is in the session (#442).
    pub fn warnings(&self) -> Vec<String> {
        self.nodes
            .iter()
            .filter(|n| n.kind == Kind::World.name())
            .filter_map(|n| match World::read(&n.id, &n.params) {
                Ok(World { source: Source::Far(a), .. }) => Some(format!("instrument {}: world node '{}': listens over the relay for '{a}' – it plays only while the deck it names is in the session (#442)", self.id, n.id)),
                _ => None,
            })
            .collect()
    }

    /// `node.port` → the node's kind, when `port` is one of its control inputs
    pub fn control_input(&self, path: &str) -> Result<Kind> {
        let (node, port) = split_ref(path);
        let Some(n) = self.nodes.iter().find(|n| n.id == node) else {
            bail!("instrument {}: no node '{node}' ({path})", self.id)
        };
        let Some(kind) = Kind::parse(&n.kind) else { bail!("instrument {}: unknown kind '{}'", self.id, n.kind) };
        match kind.input(port).map(|i| kind.inputs()[i].ty) {
            Some(PortType::Control) => Ok(kind),
            _ => bail!("instrument {}: {path} is not a control input of {}", self.id, kind.name()),
        }
    }

    /// Its own values, as a track without a preset plays them: every exposed control input and every other one written on a
    /// node, by `node.port`. One a cable drives is left out, a preset cannot set it.
    pub fn own_values(&self) -> BTreeMap<String, f32> {
        let written = self.nodes.iter().flat_map(|n| n.params.keys().map(move |port| format!("{}.{port}", n.id)));
        let shown = self.expose.iter().map(|e| canonical(&e.path));
        shown.chain(written).filter(|path| !self.links.iter().any(|l| canonical(&l.to) == *path)).filter_map(|path| Some((path.clone(), self.value_at(&path)?))).collect()
    }

    /// where the control input `path` stands: as written, else its kind's default
    fn value_at(&self, path: &str) -> Option<f32> {
        let kind = self.control_input(path).ok()?;
        let (node, port) = split_ref(path);
        match self.nodes.iter().find(|n| n.id == node)?.params.get(port) {
            Some(v) => v.as_float().map(|f| f as f32).or_else(|| v.as_integer().map(|i| i as f32)),
            None => Some(crate::params::spec(kind, port).default),
        }
    }

    /// This instrument with the values `other` has on the control inputs of the nodes both have: what was turned goes, the
    /// nodes, cables and addresses stay.
    pub fn with_values_of(&self, other: &Instrument) -> Instrument {
        let mut out = self.clone();
        for n in &mut out.nodes {
            let Some(o) = other.nodes.iter().find(|o| o.id == n.id && o.kind == n.kind) else { continue };
            let Some(kind) = Kind::parse(&n.kind) else { continue };
            for port in kind.inputs().iter().filter(|p| p.ty == PortType::Control) {
                match o.params.get(port.name) {
                    Some(v) => drop(n.params.insert(port.name.to_string(), v.clone())),
                    None => drop(n.params.remove(port.name)),
                }
            }
        }
        out
    }

    /// Apply a folded preset (preset.rs `Resolved`): the routing changes first (an added link replaces the input's
    /// link, `unlink` removes it), then each value is written as its node's param. A value on a linked input is an
    /// error – the link would win (feel.rs's nudges have the same rule).
    pub fn patch(&self, preset: &Resolved) -> Result<Patch> {
        if preset.instrument != self.id {
            bail!("a preset of '{}' applied to the instrument '{}'", preset.instrument, self.id);
        }
        for target in preset.unlink.iter().chain(preset.links.keys()) {
            let (node, port) = split_ref(target);
            let known = self.nodes.iter().find(|n| n.id == node).and_then(|n| Kind::parse(&n.kind)?.input(port));
            if known.is_none() {
                bail!("instrument {}: no input {target} to re-route", self.id);
            }
        }
        let mut links: Vec<LinkDef> = self
            .links
            .iter()
            .filter(|l| !preset.unlink.contains(&canonical(&l.to)) && !preset.links.contains_key(&canonical(&l.to)))
            .cloned()
            .collect();
        links.extend(preset.links.values().cloned());
        let mut nodes = self.nodes.clone();
        for (path, v) in &preset.values {
            self.control_input(path)?;
            if !v.is_finite() {
                bail!("instrument {}: {path} = {v} is not a number", self.id);
            }
            if links.iter().any(|l| canonical(&l.to) == canonical(path)) {
                bail!("instrument {}: {path} is linked – a preset value needs an unlinked input", self.id);
            }
            let (node, port) = split_ref(path);
            let n = nodes.iter_mut().find(|n| n.id == node).expect("checked by control_input");
            n.params.insert(port.to_string(), toml::Value::Float(f64::from(*v)));
        }
        for m in preset.mappings.values() {
            self.control_input(&m.target)?;
        }
        let patch = Patch {
            nodes,
            links,
            out: self.out.clone(),
            mappings: preset.mappings.values().cloned().collect(),
            preset_links: preset.links.keys().map(|k| canonical(k)).collect(),
        };
        patch.graph().with_context(|| format!("instrument {} with its preset", self.id))?;
        Ok(patch)
    }
}

/// `node` → `node.out`, so a link's `to` compares with a path
pub(crate) fn canonical(r: &str) -> String {
    let (n, p) = split_ref(r);
    format!("{n}.{p}")
}
