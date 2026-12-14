//! Editing a rig, an instrument or a preset by graph gestures (#434, research/MODULE-WIRING.md §2 and §5 `wire_edit`):
//! one op rewrites the one home of a cable or node, in the document's own words – a rig's `route`, an instrument's
//! `link` and `node`, a preset's `link` / `unlink`. Nothing here checks the result as a whole: that is the validation the
//! core has (validate.rs `Request`), which the editor runs after each op – the Compile for data (§2). Platform-free, for
//! the native editor (#444; owner 2026-11-09: hand-wiring UI is native only); no GUI here.
//!
//! - **Connect** `from → to`: in a rig the ends are `<track>:<node>.<port>` (and `being:<input>`, `policy:<port>`),
//!   relative only (W4); both ends in one track is the instrument's business and refused. In an instrument the ends are
//!   `node.port`. A cable into a control input replaces the one there (the library tells the port's type; an unknown
//!   kind adds, and the check says "already has a link"). In a preset it is a re-route (`link`).
//! - **Disconnect** `to` (from `from`, or every cable into it): a rig's route, an instrument's link; in a preset its own
//!   link goes, an instrument's is listed in `unlink`.
//! - **Add / remove a node** (an instrument): a node with its params; removing takes its cables and its `expose` along
//!   and clears an `out` that named it – the instrument is silent then, and the check says whether that holds.
//! - **Add / remove a track** (a rig): a track of a known instrument; removing takes its routes, its persona and mood
//!   entries and its sticks along.
//! - **"used by N"** (`used_by`): which tracks of which rigs play an instrument – the editor says it before an edit of a
//!   shared instrument (EDITOR.md §4). The rigs are the catalog's list, handed in.
//! - **The text view** (`Doc::to_toml` / `from_toml`; owner 2026-11-08: TOML if it makes sense long-term, identifiably
//!   related to the nodes): the same serde form the core sets ship in (deck/native/rigs) and the deck image reads; the
//!   ids in the text are the view's ids. Stored as JSON as today; comments are not kept (§6 Q5).
use super::address::{Address, Leaf, Place};
use super::bundle::Bundle;
use super::wiring::Home;
use super::instrument::canonical;
use super::{Instrument, Library, Preset, Rig, Route, Track};
use crate::graph::{Kind, PortType};
use crate::scene::{LinkDef, NodeDef};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// A document the editor changes, by its catalog kind (validate.rs `Request::kind`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "document", rename_all = "lowercase")]
pub enum Doc {
    Rigs(Box<Rig>),
    Instruments(Instrument),
    Presets(Preset),
}

/// One gesture of the graph as a change of a document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Op {
    Connect {
        from: String,
        to: String,
        #[serde(default = "one")]
        scale: f32,
        #[serde(default)]
        offset: f32,
    },
    /// a control input's value (`node.port`), on the preset or the instrument that holds it
    SetValue {
        path: String,
        value: f32,
    },
    /// a track's fields, those given (#456: the mixer and the assignment move into the editor); `preset` Some("") takes
    /// the preset off – the track plays its instrument's own values
    SetTrack {
        id: String,
        #[serde(default)]
        instrument: Option<String>,
        #[serde(default)]
        preset: Option<String>,
        #[serde(default)]
        gain: Option<f32>,
        #[serde(default)]
        pan: Option<f32>,
        #[serde(default)]
        mute: Option<bool>,
    },
    Disconnect {
        to: String,
        #[serde(default)]
        from: Option<String>,
    },
    AddNode {
        id: String,
        kind: String,
        #[serde(default)]
        params: toml::Table,
    },
    RemoveNode {
        id: String,
    },
    AddTrack {
        id: String,
        instrument: String,
        #[serde(default)]
        preset: Option<String>,
    },
    RemoveTrack {
        id: String,
    },
    /// a far world node's `address` (world.rs; #477: a holder picked from the toon's address book), on its instrument
    SetAddress {
        node: String,
        address: String,
    },
    /// the rig's body model (`body.model`, rig/body.rs): a `.glb` by its CDN path from the root; none or "" takes the
    /// body off – the rig stands as its being. The body's height and pores stay on a set (#1146: the Creator's body
    /// slot's change, shared/rig-designer assignment.ts `setBody`)
    SetBody {
        model: Option<String>,
    },
    /// the rig's policy (`policy.module`, rig/policy.rs #408): the `module:<id>` of the control module that drives the
    /// tracks; none or "" takes the policy off. The policy's seed and parameter values stay on a set (#1146: the
    /// Creator's "New policy" attach, shared/rig-designer assignment.ts `setPolicy`)
    SetPolicy {
        module: Option<String>,
    },
}

fn one() -> f32 {
    1.0
}

/// a name of the grammar (rig/address.rs): no `/ : . @ #`, no space, not empty
fn word(s: &str, what: &str) -> Result<(), String> {
    match Address::parse(s) {
        Ok(a) if a.is_relative() && matches!(a.leaf, Leaf::Port { track: None, ref port, .. } if port == "out") && !s.contains('.') => Ok(()),
        _ => Err(format!("'{s}' is not {what} (letters, digits, `_` and `-`)")),
    }
}

/// the port type of `node.port` in `nodes`, when the kind is known
fn input_type(nodes: &[NodeDef], node: &str, port: &str) -> Option<PortType> {
    let n = nodes.iter().find(|n| n.id == node)?;
    let kind = Kind::parse(&n.kind)?;
    kind.input(port).map(|i| kind.inputs()[i].ty)
}

impl Doc {
    pub fn kind(&self) -> &'static str {
        match self {
            Doc::Rigs(_) => "rigs",
            Doc::Instruments(_) => "instruments",
            Doc::Presets(_) => "presets",
        }
    }

    /// the catalog id: a rig's subject, an instrument's or preset's id
    pub fn id(&self) -> &str {
        match self {
            Doc::Rigs(r) => &r.subject,
            Doc::Instruments(i) => &i.id,
            Doc::Presets(p) => &p.id,
        }
    }

    /// the document as TOML – the form the core sets ship in
    pub fn to_toml(&self) -> Result<String> {
        let text = match self {
            Doc::Rigs(r) => toml::to_string(r),
            Doc::Instruments(i) => toml::to_string(i),
            Doc::Presets(p) => toml::to_string(p),
        };
        text.with_context(|| format!("{} {} as TOML", self.kind(), self.id()))
    }

    /// a document from its TOML (`kind` as validate.rs names them)
    pub fn from_toml(kind: &str, text: &str) -> Result<Doc, String> {
        let say = |e: toml::de::Error| format!("{kind}: {e}");
        match kind {
            "rigs" => toml::from_str(text).map(|r| Doc::Rigs(Box::new(r))).map_err(say),
            "instruments" => toml::from_str(text).map(Doc::Instruments).map_err(say),
            "presets" => toml::from_str(text).map(Doc::Presets).map_err(say),
            other => Err(format!("unknown kind '{other}' (instruments, presets, rigs)")),
        }
    }

    /// `op` applied to this document (see the module's doc); `Err` in the document's words, the document unchanged
    pub fn apply(&mut self, op: &Op, lib: &Library) -> Result<(), String> {
        match self {
            Doc::Rigs(r) => rig(r, op, lib),
            Doc::Instruments(i) => instrument(i, op),
            Doc::Presets(p) => preset(p, op, lib),
        }
    }
}

fn rig(r: &mut Rig, op: &Op, lib: &Library) -> Result<(), String> {
    let who = format!("rig {}", r.subject);
    match op {
        Op::Connect { from, to, scale, offset } => {
            r.route_end(from, false)?;
            r.route_end(to, true)?;
            let (a, b) = (Address::leaf(from)?, Address::leaf(to)?);
            if let (Leaf::Port { track: Some(x), .. }, Leaf::Port { track: Some(y), .. }) = (&a, &b) {
                if x == y {
                    return Err(format!("{who}: both ends are in track '{x}' – inside a track the instrument's `link` is the cable's home: edit the instrument"));
                }
            }
            // a control input takes one cable: the new one replaces it (the being's inputs are control)
            let control = match &b {
                Leaf::Port { track: Some(t), node, port } => {
                    let inst = r.tracks.iter().find(|x| &x.id == t).and_then(|x| lib.instruments.get(&x.instrument));
                    inst.and_then(|i| input_type(&i.nodes, node, port)) == Some(PortType::Control)
                }
                // a track's gates (`@open`, route_end admits no other member) are control too
                Leaf::Being(_) | Leaf::Member { .. } => true,
                _ => false,
            };
            if control {
                r.routes.retain(|x| Address::leaf(&x.to).ok().as_ref() != Some(&b));
            }
            r.routes.push(Route { from: from.clone(), to: to.clone(), scale: *scale, offset: *offset });
            Ok(())
        }
        Op::Disconnect { to, from } => {
            let b = Address::leaf(to).map_err(|e| format!("{who}: '{to}': {e}"))?;
            let a = from.as_deref().map(Address::leaf).transpose().map_err(|e| format!("{who}: {e}"))?;
            let before = r.routes.len();
            r.routes.retain(|x| !(Address::leaf(&x.to).ok().as_ref() == Some(&b) && a.as_ref().is_none_or(|a| Address::leaf(&x.from).ok().as_ref() == Some(a))));
            if r.routes.len() == before {
                return Err(format!("{who}: no route into '{to}'{}", from.as_deref().map(|f| format!(" from '{f}'")).unwrap_or_default()));
            }
            Ok(())
        }
        Op::SetValue { .. } => Err(format!("{who}: a value is its preset's or its instrument's")),
        Op::SetTrack { id, instrument, preset, gain, pan, mute } => {
            if let Some(i) = instrument {
                if !lib.instruments.contains_key(i) {
                    return Err(format!("{who}: unknown instrument \"{i}\""));
                }
            }
            let t = r.tracks.iter_mut().find(|t| &t.id == id).ok_or_else(|| format!("{who}: no track '{id}'"))?;
            if let Some(i) = instrument {
                if t.instrument != *i {
                    t.instrument_pin = None;
                }
                t.instrument = i.clone();
            }
            if let Some(p) = preset {
                if p.is_empty() {
                    t.preset = None;
                    t.preset_pin = None;
                } else {
                    if t.preset.as_ref() != Some(p) {
                        t.preset_pin = None;
                    }
                    t.preset = Some(p.clone());
                }
            }
            if let Some(g) = gain {
                t.gain = *g;
            }
            if let Some(p) = pan {
                t.pan = *p;
            }
            if let Some(m) = mute {
                t.mute = *m;
            }
            Ok(())
        }
        Op::AddNode { .. } | Op::RemoveNode { .. } => Err(format!("{who}: a rig has tracks, not nodes – add a track, or edit the track's instrument")),
        Op::SetAddress { .. } => Err(format!("{who}: an address is its world node's – edit the track's instrument")),
        Op::SetBody { model } => {
            match model.as_deref().filter(|m| !m.is_empty()) {
                Some(m) => {
                    // the Creator's contract (assignment.ts `setBody`): the model set, the rest of the body kept
                    let body = super::body::Body { model: m.to_string(), height: r.body.as_ref().and_then(|b| b.height), pores: r.body.as_ref().map(|b| b.pores.clone()).unwrap_or_default() };
                    let problems = body.problems();
                    if !problems.is_empty() {
                        return Err(format!("{who}: {}", problems.join("; ")));
                    }
                    r.body = Some(body);
                }
                None => r.body = None,
            }
            Ok(())
        }
        Op::SetPolicy { module } => {
            match module.as_deref().filter(|m| !m.is_empty()) {
                Some(m) => {
                    word(m, "a module id")?;
                    // the Creator's contract (assignment.ts `setPolicy`): the module set, the rest of the policy kept
                    let (seed, values) = r.policy.as_ref().map(|p| (p.seed, p.values.clone())).unwrap_or_default();
                    r.policy = Some(super::policy::Policy { module: m.to_string(), seed, values });
                }
                None => r.policy = None,
            }
            Ok(())
        }
        Op::AddTrack { id, instrument, preset } => {
            word(id, "a track id")?;
            if r.tracks.iter().any(|t| &t.id == id) {
                return Err(format!("{who}: track '{id}' is there already"));
            }
            if id == super::policy::NODE || id == super::address::BEING || id == super::address::SOUND || id == super::address::CLOCK || id == super::address::CAMERA || id == super::address::SPOT {
                return Err(format!("{who}: the track id '{id}' is reserved"));
            }
            if !lib.instruments.contains_key(instrument) {
                return Err(format!("{who}: unknown instrument \"{instrument}\""));
            }
            r.tracks.push(Track { id: id.clone(), instrument: instrument.clone(), preset: preset.clone(), instrument_pin: None, preset_pin: None, gain: 1.0, pan: 0.0, mute: false, takes: None });
            Ok(())
        }
        Op::RemoveTrack { id } => {
            let before = r.tracks.len();
            r.tracks.retain(|t| &t.id != id);
            if r.tracks.len() == before {
                return Err(format!("{who}: no track '{id}'"));
            }
            let in_track = |s: &str| matches!(Address::leaf(s), Ok(Leaf::Port { track: Some(t), .. }) if &t == id);
            r.routes.retain(|x| !in_track(&x.from) && !in_track(&x.to));
            for v in r.personas.values_mut().chain(r.moods.values_mut()) {
                v.presets.remove(id);
                v.values.retain(|k, _| !in_track(k));
            }
            if let Some(sticks) = r.sticks.as_mut() {
                for s in sticks.iter_mut().flatten() {
                    if in_track(s) {
                        s.clear();
                    }
                }
            }
            Ok(())
        }
    }
}

fn instrument(i: &mut Instrument, op: &Op) -> Result<(), String> {
    let who = format!("instrument {}", i.id);
    let end = |s: &str| -> Result<(String, String), String> {
        match Address::leaf(s).map_err(|e| format!("{who}: '{s}': {e}"))? {
            Leaf::Port { track: None, node, port } => {
                if !i.nodes.iter().any(|n| n.id == node) {
                    return Err(format!("{who}: no node '{node}' ({s})"));
                }
                Ok((node, port))
            }
            _ => Err(format!("{who}: '{s}' – inside an instrument a cable end is node.port")),
        }
    };
    match op {
        Op::Connect { from, to, scale, offset } => {
            end(from)?;
            let (node, port) = end(to)?;
            if input_type(&i.nodes, &node, &port) == Some(PortType::Control) {
                i.links.retain(|l| canonical(&l.to) != canonical(to));
            }
            i.links.push(LinkDef { from: from.clone(), to: to.clone(), scale: *scale, offset: *offset, map: Vec::new() });
            Ok(())
        }
        Op::Disconnect { to, from } => {
            let before = i.links.len();
            i.links.retain(|l| !(canonical(&l.to) == canonical(to) && from.as_deref().is_none_or(|f| canonical(&l.from) == canonical(f))));
            if i.links.len() == before {
                return Err(format!("{who}: no link into '{to}'{}", from.as_deref().map(|f| format!(" from '{f}'")).unwrap_or_default()));
            }
            Ok(())
        }
        Op::AddNode { id, kind, params } => {
            word(id, "a node id")?;
            if i.nodes.iter().any(|n| &n.id == id) {
                return Err(format!("{who}: node '{id}' is there already"));
            }
            if Kind::parse(kind).is_none() && !kind.starts_with(crate::modreg::PREFIX) {
                return Err(format!("{who}: unknown kind '{kind}'"));
            }
            i.nodes.push(NodeDef { id: id.clone(), kind: kind.clone(), params: params.clone() });
            Ok(())
        }
        Op::RemoveNode { id } => {
            let before = i.nodes.len();
            i.nodes.retain(|n| &n.id != id);
            if i.nodes.len() == before {
                return Err(format!("{who}: no node '{id}'"));
            }
            let of_node = |s: &str| super::address::node_port(s).0 == id;
            i.links.retain(|l| !of_node(&l.from) && !of_node(&l.to));
            i.expose.retain(|e| !of_node(&e.path));
            if i.out.as_deref().is_some_and(of_node) {
                i.out = None;
            }
            Ok(())
        }
        Op::SetTrack { .. } => Err(format!("{who}: a track is the rig's")),
        Op::SetValue { path, value } => {
            let (node, port) = path.split_once('.').ok_or_else(|| format!("{who}: '{path}' is not node.port"))?;
            let n = i.nodes.iter_mut().find(|n| n.id == node).ok_or_else(|| format!("{who}: no node '{node}'"))?;
            n.params.insert(port.to_string(), toml::Value::Float(f64::from(*value)));
            Ok(())
        }
        Op::AddTrack { .. } | Op::RemoveTrack { .. } => Err(format!("{who}: an instrument has nodes, not tracks – edit the rig")),
        Op::SetBody { .. } => Err(format!("{who}: a body is its rig's")),
        Op::SetPolicy { .. } => Err(format!("{who}: a policy is its rig's")),
        Op::SetAddress { node, address } => {
            let n = i.nodes.iter_mut().find(|n| &n.id == node).ok_or_else(|| format!("{who}: no node '{node}'"))?;
            if n.kind != Kind::World.name() {
                return Err(format!("{who}: node '{node}' is no world node – only a far world node has an address"));
            }
            // the world node's own reading is the check (a far source, an address that parses and names a place)
            let mut params = n.params.clone();
            params.insert("address".into(), toml::Value::String(address.clone()));
            crate::world::World::read(node, &params).map_err(|e| format!("{who}: {e:#}"))?;
            n.params = params;
            Ok(())
        }
    }
}

fn preset(p: &mut Preset, op: &Op, lib: &Library) -> Result<(), String> {
    let who = format!("preset {}", p.id);
    match op {
        Op::SetValue { path, value } => {
            p.values.insert(canonical(path), *value);
            Ok(())
        }
        Op::Connect { from, to, scale, offset } => {
            for s in [from, to] {
                if !matches!(Address::leaf(s), Ok(Leaf::Port { track: None, .. })) {
                    return Err(format!("{who}: '{s}' – a preset's re-route joins node.port ends of its instrument"));
                }
            }
            p.links.retain(|l| canonical(&l.to) != canonical(to));
            p.unlink.retain(|u| canonical(u) != canonical(to));
            p.links.push(LinkDef { from: from.clone(), to: to.clone(), scale: *scale, offset: *offset, map: Vec::new() });
            Ok(())
        }
        Op::Disconnect { to, .. } => {
            let before = p.links.len();
            p.links.retain(|l| canonical(&l.to) != canonical(to));
            if p.links.len() == before {
                // the instrument's own link: the preset removes it
                let has = lib.instruments.get(&p.instrument).is_some_and(|i| i.links.iter().any(|l| canonical(&l.to) == canonical(to)));
                if !has {
                    return Err(format!("{who}: no link into '{to}', neither the preset's nor the instrument's"));
                }
                if !p.unlink.iter().any(|u| canonical(u) == canonical(to)) {
                    p.unlink.push(to.clone());
                }
            }
            Ok(())
        }
        _ => Err(format!("{who}: a preset holds values and re-routes – nodes, tracks, the body and the policy are the instrument's and the rig's")),
    }
}

/// both ends in one track: that track and the ends as its instrument names them (`node.port`)
fn inside_track(from: &str, to: &str) -> Result<Option<(String, String, String)>, String> {
    Ok(match (Address::leaf(from)?, Address::leaf(to)?) {
        (Leaf::Port { track: Some(x), node: n1, port: p1 }, Leaf::Port { track: Some(y), node: n2, port: p2 }) if x == y => Some((x, format!("{n1}.{p1}"), format!("{n2}.{p2}"))),
        _ => None,
    })
}

/// A pinned copy is never edited, and the newest document of its id is not what the track plays. A cable inside a track is
/// its instrument's, so only `instrument_pin` refuses one: a track with just a `preset_pin` still takes cables.
fn unpinned(track: &str, pin: &Option<super::content::Pin>) -> Result<(), String> {
    match pin {
        Some(pin) => Err(format!("track '{track}' plays {}, a pinned version: it cannot be changed", pin.key())),
        None => Ok(()),
    }
}

impl Bundle {
    pub(super) fn wire_document(&self, from: &str, to: &str) -> Result<String, String> {
        match inside_track(from, to)? {
            Some((track, ..)) => self.rig.tracks.iter().find(|t| t.id == track)
                .map(|t| format!("instrument:{}", t.instrument))
                .ok_or_else(|| format!("No track '{track}'.")),
            None => Ok(format!("rig:{}", self.rig.subject)),
        }
    }

    fn on_instrument(&self, track: &str, op: &Op) -> Result<Bundle, String> {
        let t = self.rig.tracks.iter().find(|t| t.id == track).ok_or_else(|| format!("rig {}: no track '{track}'", self.rig.subject))?;
        unpinned(track, &t.instrument_pin)?;
        let id = &t.instrument;
        let at = self.instruments.iter().position(|i| &i.id == id).ok_or_else(|| format!("rig {}: unknown instrument \"{id}\"", self.rig.subject))?;
        let mut doc = Doc::Instruments(self.instruments[at].clone());
        doc.apply(op, &self.library())?;
        let Doc::Instruments(changed) = doc else { unreachable!("an instrument stays an instrument") };
        let mut next = self.clone();
        next.instruments[at] = changed;
        Ok(next)
    }

    fn on_rig(&self, op: &Op) -> Result<Bundle, String> {
        let mut doc = Doc::Rigs(Box::new(self.rig.clone()));
        doc.apply(op, &self.library())?;
        let Doc::Rigs(rig) = doc else { unreachable!("a rig stays a rig") };
        Ok(Bundle { rig: *rig, ..self.clone() })
    }

    /// A far world node's address in a track (#477), on the track's instrument.
    pub fn address_set(&self, track: &str, node: &str, address: &str) -> Result<Bundle, String> {
        self.on_instrument(track, &Op::SetAddress { node: node.to_string(), address: address.to_string() })
    }

    /// A control input's value in a track (`path` = `node.port`), on the document it is stored in: the track's preset, else its
    /// instrument. A mood's own value can still override it while that mood plays.
    pub fn value_set(&self, track: &str, path: &str, value: f32) -> Result<Bundle, String> {
        let op = Op::SetValue { path: path.to_string(), value };
        let t = self.rig.tracks.iter().find(|t| t.id == track).ok_or_else(|| format!("rig {}: no track '{track}'", self.rig.subject))?;
        match &t.preset {
            Some(preset) => {
                unpinned(track, &t.preset_pin)?;
                let at = self.presets.iter().position(|p| &p.id == preset).ok_or_else(|| format!("rig {}: unknown preset \"{preset}\"", self.rig.subject))?;
                let mut doc = Doc::Presets(self.presets[at].clone());
                doc.apply(&op, &self.library())?;
                let Doc::Presets(changed) = doc else { unreachable!("a preset stays a preset") };
                let mut next = self.clone();
                next.presets[at] = changed;
                Ok(next)
            }
            None => self.on_instrument(track, &op),
        }
    }

    /// A track's fields set on the rig (the mixer, the inspector).
    pub fn track_set(&self, op: &Op) -> Result<Bundle, String> {
        self.on_rig(op)
    }

    /// The rig's body model set (`Some`, the body's height and pores kept) or its body taken off (`None` or "") –
    /// the Creator's body slot's change (#1146), on the rig.
    pub fn body_set(&self, model: Option<&str>) -> Result<Bundle, String> {
        self.on_rig(&Op::SetBody { model: model.map(str::to_string) })
    }

    /// The rig's policy module set (`Some`, its seed and parameter values kept) or the policy taken off (`None` or "")
    /// – the Creator's "New policy" attach (#1146), on the rig. `descriptor` rides along in the bundle like a new
    /// track's module: the catalog's own of the module document, or the one `rig_policy_descriptor` says the template's
    /// build will declare – a rig's check looks the policy's module up there.
    pub fn policy_set(&self, module: Option<&str>, descriptor: Option<&deck_catalog::Descriptor>) -> Result<Bundle, String> {
        let mut next = self.on_rig(&Op::SetPolicy { module: module.map(str::to_string) })?;
        if module.is_some_and(|m| !m.is_empty()) {
            if let Some(d) = descriptor {
                if !next.modules.iter().any(|x| x.name == d.name) {
                    next.modules.push(d.clone());
                }
            }
        }
        Ok(next)
    }

    /// A cable drawn between two `track:node.port` ends, on the document that holds it (#431): inside one track its
    /// instrument's `link`, between tracks the rig's `route`.
    pub fn connected(&self, from: &str, to: &str) -> Result<Bundle, String> {
        self.connected_scaled(from, to, 1.0, 0.0)
    }

    pub(super) fn connected_scaled(&self, from: &str, to: &str, scale: f32, offset: f32) -> Result<Bundle, String> {
        match inside_track(from, to)? {
            Some((track, f, t)) => self.on_instrument(&track, &Op::Connect { from: f, to: t, scale, offset }),
            None => self.on_rig(&Op::Connect { from: from.to_string(), to: to.to_string(), scale, offset }),
        }
    }

    /// A node of `kind` added to track `track`'s instrument, under a fresh id from the kind's name: the bundle, the id.
    pub fn node_added(&self, track: &str, kind: &str) -> Result<(Bundle, String), String> {
        let id = fresh(kind.rsplit(':').next().unwrap_or(kind), &self.node_ids(track)?);
        Ok((self.on_instrument(track, &Op::AddNode { id: id.clone(), kind: kind.to_string(), params: toml::Table::new() })?, id))
    }

    /// A palette entry with authored parameters, committed through the same instrument edit as a plain node.
    pub(super) fn spore_node_added(&self, track: &str, base: &str, kind: Kind, params: toml::Table) -> Result<(Bundle, String), String> {
        let id = fresh(base, &self.node_ids(track)?);
        let op = Op::AddNode { id: id.clone(), kind: kind.name().into(), params };
        Ok((self.on_instrument(track, &op)?, id))
    }

    /// A far world node added to track `track`, listening to `holder`'s first event output (`held` is the holder's rig):
    /// the bundle, the node's id.
    pub fn far_added(&self, track: &str, holder: &Place, held: &Bundle) -> Result<(Bundle, String), String> {
        let played = held.play(None, None).map_err(|e| format!("{holder}: {e:#}"))?;
        let w = played.wiring().map_err(|e| format!("{holder}: {e:#}"))?;
        let leaf = w.nodes.iter().find_map(|n| n.outputs.iter().find(|p| p.ty == super::wiring::port_type(PortType::Event)).and_then(|p| n.address(&p.name)));
        let leaf = leaf.ok_or_else(|| format!("{holder} sends no events – nothing for a far node to listen to"))?;
        let address = format!("{holder}/{leaf}");
        let id = fresh("far", &self.node_ids(track)?);
        let mut params = toml::Table::new();
        params.insert("source".into(), "far".into());
        params.insert("address".into(), address.into());
        params.insert("listen".into(), toml::Value::Array(vec![crate::world::NOTE_NAMES[0].into()]));
        Ok((self.on_instrument(track, &Op::AddNode { id: id.clone(), kind: Kind::World.name().to_string(), params })?, id))
    }

    /// Node `node` of track `track` removed from its instrument, its cables with it.
    /// #1255 review: a sensor route (`motion:tilt.x` → a knob) goes with the last node reading its sensor in the track it
    /// lands in – no route outlives its Motion or Camera spore.
    pub fn node_removed(&self, track: &str, node: &str) -> Result<Bundle, String> {
        let mut next = self.on_instrument(track, &Op::RemoveNode { id: node.to_string() })?;
        let read = |b: &Bundle, r: &super::Route| match Address::leaf(&r.to) {
            Ok(Leaf::Port { track: Some(t), .. }) => b.track_nodes(&t).is_none_or(|nodes| super::address::sensor_read_by(&r.from, nodes)),
            _ => true,
        };
        let keep: Vec<bool> = next.rig.routes.iter().map(|r| !super::address::sensor_source(&r.from) || read(&next, r)).collect();
        let mut kept = keep.into_iter();
        next.rig.routes.retain(|_| kept.next().unwrap_or(true));
        Ok(next)
    }

    /// the nodes of track `track`'s instrument; None: no such track or instrument
    pub(super) fn track_nodes(&self, track: &str) -> Option<&[crate::scene::NodeDef]> {
        let t = self.rig.tracks.iter().find(|t| t.id == track)?;
        self.instruments.iter().find(|i| i.id == t.instrument).map(|i| i.nodes.as_slice())
    }

    /// A track playing `instrument` added to the rig under a fresh id from the instrument's (the instrument joins the
    /// bundle when it is new to it): the bundle, the track's id.
    pub fn track_added(&self, instrument: &Instrument) -> Result<(Bundle, String), String> {
        let mut next = self.clone();
        if !next.instruments.iter().any(|i| i.id == instrument.id) {
            next.instruments.push(instrument.clone());
        }
        let base: String = instrument.id.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect();
        let taken: Vec<String> = self.rig.tracks.iter().map(|t| t.id.clone()).chain(super::address::RESERVED_SCOPES.iter().map(|s| s.to_string())).collect();
        let id = fresh(&base, &taken);
        Ok((next.on_rig(&Op::AddTrack { id: id.clone(), instrument: instrument.id.clone(), preset: None })?, id))
    }

    /// A track playing the instrument that wraps a module (`assign::module_track`), the module's descriptor carried along
    pub fn module_track_added(&self, instrument: &Instrument, descriptor: &deck_catalog::Descriptor) -> Result<(Bundle, String), String> {
        let mut with = self.clone();
        if !with.modules.iter().any(|d| d.name == descriptor.name) {
            with.modules.push(descriptor.clone());
        }
        with.track_added(instrument)
    }

    /// Track `track` removed, its routes, variants and sticks with it.
    pub fn track_removed(&self, track: &str) -> Result<Bundle, String> {
        self.on_rig(&Op::RemoveTrack { id: track.to_string() })
    }

    fn node_ids(&self, track: &str) -> Result<Vec<String>, String> {
        let t = self.rig.tracks.iter().find(|t| t.id == track).ok_or_else(|| format!("rig {}: no track '{track}'", self.rig.subject))?;
        Ok(self.instruments.iter().find(|i| i.id == t.instrument).map(|i| i.nodes.iter().map(|n| n.id.clone()).collect()).unwrap_or_default())
    }

    /// The cable `from` → `to` cut, on the document its `home` says (#431); the sentence why when no gesture may change it.
    pub fn cut(&self, from: &str, to: &str, home: &Home) -> Result<Bundle, String> {
        match home {
            Home::Route { .. } => self.on_rig(&Op::Disconnect { to: to.to_string(), from: Some(from.to_string()) }),
            Home::Instrument { track } => {
                let (_, f, t) = inside_track(from, to)?.ok_or_else(|| format!("{from} → {to} is not inside track '{track}'"))?;
                self.on_instrument(track, &Op::Disconnect { to: t, from: Some(f) })
            }
            Home::Preset { preset, .. } => Err(format!("{from} → {to} is a re-route of preset {preset}: edit the preset")),
            Home::Compiled => Err(format!("{from} → {to} is made by the rig's flatten: it cannot be cut")),
            Home::Bound => Err(format!("{from} → {to} is bound by the module's Rust: it cannot be cut")),
        }
    }
}

/// `base`, else `base2`, `base3` … – the first not in `taken`
fn fresh(base: &str, taken: &[String]) -> String {
    let base = if base.is_empty() { "node" } else { base };
    std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base}{n}"))).find(|id| !taken.contains(id)).expect("an endless list has a free id")
}

/// The kinds an author adds to an instrument by name alone: the graph kinds a scene does not own once; a world node
/// comes with its source (`Bundle::far_added`).
pub fn node_kinds() -> Vec<&'static str> {
    Kind::ALL.iter().filter(|k| !super::instrument::SCENE_ONLY.contains(k) && **k != Kind::World).map(|k| k.name()).collect()
}

/// Which tracks of which rigs play `instrument`: (subject, track), in the rigs' order – "used by N" before an edit.
pub fn used_by(rigs: &[Rig], instrument: &str) -> Vec<(String, String)> {
    rigs.iter().flat_map(|r| r.tracks.iter().filter(|t| t.instrument == instrument).map(|t| (r.subject.clone(), t.id.clone()))).collect()
}

/// `{ kind, document, op, instruments?: [..] }` → the changed document as JSON (the hosts' form; the check is
/// validate.rs's `rig_problems` afterwards)
pub fn edit_json(request: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct Request {
        #[serde(flatten)]
        doc: Doc,
        op: Op,
        #[serde(default)]
        instruments: Vec<Instrument>,
    }
    let mut r: Request = serde_json::from_str(request).context("not an edit request { kind, document, op, instruments? }")?;
    let lib = Library::new(r.instruments.clone(), []);
    r.doc.apply(&r.op, &lib).map_err(anyhow::Error::msg)?;
    Ok(serde_json::to_string(&r.doc)?)
}

/// `{ kind, document }` → `{ "toml": "…" }`
pub fn to_toml_json(request: &str) -> Result<String> {
    let doc: Doc = serde_json::from_str(request).context("not a document { kind, document }")?;
    Ok(serde_json::json!({ "toml": doc.to_toml()? }).to_string())
}

/// `{ kind, toml }` → the document as JSON (`{ kind, document }`)
pub fn from_toml_json(request: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct Request {
        kind: String,
        toml: String,
    }
    let r: Request = serde_json::from_str(request).context("not a text { kind, toml }")?;
    let doc = Doc::from_toml(&r.kind, &r.toml).map_err(anyhow::Error::msg)?;
    Ok(serde_json::to_string(&doc)?)
}

#[cfg(test)]
mod gesture_tests {
    use super::*;

    fn catpope() -> Bundle {
        Bundle::core("character.catpope").expect("the core rig").expect("it reads")
    }

    fn fixture(text: &str) -> Bundle {
        toml::from_str(text).expect("the far-outlets fixture's rig")
    }

    #[test]
    fn a_node_comes_with_a_fresh_id_and_goes_with_its_cables() {
        let b = catpope();
        let (next, id) = b.node_added("drone", "lfo").expect("added");
        let (twice, id2) = next.node_added("drone", "lfo").expect("again");
        assert_eq!((id.as_str(), id2.as_str()), ("lfo", "lfo2"));
        twice.play(None, None).expect("it plays");
        let wired = twice.connected("drone:lfo2.out", "drone:fifth.cv").expect("a cable");
        let gone = wired.node_removed("drone", "lfo2").expect("removed");
        assert_eq!(gone.instruments, next.instruments, "its cable went with it");
        assert!(b.node_added("drone", "nope").unwrap_err().contains("unknown kind"));
        assert!(b.node_added("nobody", "lfo").unwrap_err().contains("no track"));
        assert!(b.node_removed("drone", "nobody").unwrap_err().contains("no node"));
    }

    /// a character without a rig: its empty rig plays nothing, is valid to save, and takes a track as any rig does
    #[test]
    fn an_empty_rig_is_silent_valid_and_takes_a_track() {
        let problems = |b: &Bundle| {
            let r = super::super::validate::Request { kind: "rigs".into(), id: b.rig.subject.clone(), document: serde_json::to_value(&b.rig).unwrap(), instruments: b.instruments.iter().map(|i| serde_json::to_value(i).unwrap()).collect(), presets: Vec::new(), ..Default::default() };
            r.problems().expect("a rig")
        };
        let e = Bundle::empty("character.nobody");
        let played = e.play(None, None).expect("it plays");
        assert!(played.tracks.is_empty() && played.engine.page.is_empty(), "nothing sounds");
        assert_eq!(played.character, "nobody", "the picture stays: its being");
        assert_eq!(e.stands_as(), Some(crate::cast::Form::Card), "no 3D model for it: its 2D picture");
        let scene = crate::scene::Scene::parse(&played.scene).expect("its scene");
        let look = scene.nodes.iter().find(|n| n.kind == "look").expect("a card stands for it");
        assert_eq!(look.params.get("who").and_then(|v| v.as_str()), Some("character:nobody"));
        assert!(!crate::cast::stage_3d(&scene), "a stage without a set: the look is a card");
        assert_eq!(Bundle::empty("item.lamp").stands_as(), None);
        assert!(!played.nodes.iter().any(|n| matches!(n.kind.as_str(), "osc" | "fm" | "noise" | "mixer" | "audio_out")), "{:?}", played.nodes.iter().map(|n| &n.kind).collect::<Vec<_>>());
        assert_eq!(problems(&e), Vec::<String>::new());
        let drone = catpope().instruments.into_iter().find(|i| i.id == "drone").expect("catpope plays a drone");
        let (one, id) = e.track_added(&drone).expect("added");
        assert_eq!((id.as_str(), one.rig.subject.as_str()), ("drone", "character.nobody"));
        assert!(!one.play(None, None).expect("it plays").tracks.is_empty());
        assert_eq!(problems(&one), Vec::<String>::new());
        let doc = serde_json::json!({ "id": "synthx", "descriptor": { "name": "synthx", "ports": [{ "name": "out", "dir": "out", "type": "audio" }], "params": [{ "name": "volume", "min": 0.0, "max": 1.0 }] } });
        let (inst, d) = super::super::assign::module_track(&doc).expect("it wraps");
        let (m, id) = e.module_track_added(&inst, &d).expect("a module track");
        assert_eq!(m.stands_as(), None, "with a track its being is its graph");
        assert_eq!((id.as_str(), m.modules.len()), ("synthx", 1));
        assert_eq!(m.module_track_added(&inst, &d).expect("again").0.modules.len(), 1, "the descriptor once");
        m.play(None, None).expect("it plays");
    }

    #[test]
    fn the_kinds_offered_are_the_ones_an_instrument_may_hold() {
        let kinds = node_kinds();
        assert!(kinds.contains(&"osc") && kinds.contains(&"lfo"));
        assert!(!kinds.contains(&"screen") && !kinds.contains(&"audio_out") && !kinds.contains(&"world"), "{kinds:?}");
    }

    #[test]
    fn a_track_comes_with_its_instrument_and_goes() {
        let b = catpope();
        let bells = fixture(include_str!("../../../demos/rigs/bells.toml"));
        let air = bells.instruments.iter().find(|i| i.id == "bells_air").expect("the instrument");
        let (next, id) = b.track_added(air).expect("added");
        assert_eq!(id, "bells_air");
        assert!(next.instruments.iter().any(|i| i.id == "bells_air"), "the instrument joined the bundle");
        next.play(None, None).expect("it plays");
        let (_, id2) = next.track_added(air).expect("again");
        assert_eq!(id2, "bells_air2");
        assert_eq!(next.track_removed(&id).expect("removed").rig, b.rig);
        assert!(b.track_removed("nobody").unwrap_err().contains("no track"));
    }

    /// the far-outlets fixture: a far node added to the keys listens to the bells' event output
    #[test]
    fn a_far_node_listens_to_its_holders_events() {
        let keys = fixture(include_str!("../../../demos/rigs/keys.toml"));
        let bells = fixture(include_str!("../../../demos/rigs/bells.toml"));
        let holder = Place::new("character", "bells");
        let (next, id) = keys.far_added("tone", &holder, &bells).expect("added");
        assert_eq!(id, "far");
        let far = next.rig.far_world_nodes(&next.library());
        let (_, _, address) = far.iter().find(|(t, n, _)| t == "tone" && *n == id).expect("a far world node");
        assert_eq!(address.to_string(), "character:bells/far:in.events");
        next.play(None, None).expect("it plays");
        let silent = fixture(&include_str!("../../../demos/rigs/bells.toml").replace("track = [{ id = \"air\", instrument = \"bells_air\" }, { id = \"far\", instrument = \"from_keys\" }]", "track = [{ id = \"air\", instrument = \"bells_air\" }]"));
        assert!(keys.far_added("tone", &holder, &silent).unwrap_err().contains("sends no events"));
    }

    #[test]
    fn a_cable_inside_a_track_lands_in_the_instrument() {
        let b = catpope();
        let next = b.connected("drone:drone.out", "drone:fifth.cv").expect("inside the track");
        assert_eq!(next.rig, b.rig, "the rig is not its home");
        assert_ne!(next.instruments, b.instruments);
    }

    #[test]
    fn a_value_lands_on_the_tracks_preset_and_plays() {
        let b = catpope();
        let next = b.value_set("drone", "drone.gain", 0.42).expect("set");
        assert_ne!(next.presets, b.presets);
        let played = next.play(None, None).expect("it plays");
        let n = played.nodes.iter().find(|n| n.id == "drone_drone").expect("the node");
        assert_eq!(n.params.get("gain").and_then(|v| v.as_float()).map(|f| f as f32), Some(0.42));
    }

    #[test]
    fn a_tracks_fields_are_set_on_the_rig() {
        let b = catpope();
        let next = b.track_set(&Op::SetTrack { id: "voice".into(), instrument: None, preset: None, gain: Some(0.5), pan: None, mute: Some(true) }).expect("set");
        let t = next.rig.tracks.iter().find(|t| t.id == "voice").expect("the track");
        assert_eq!((t.gain, t.mute), (0.5, true));
        assert!(b.track_set(&Op::SetTrack { id: "nope".into(), instrument: None, preset: None, gain: None, pan: None, mute: None }).is_err());
    }

    #[test]
    fn an_empty_preset_takes_the_track_off_its_preset() {
        let b = catpope();
        let on = b.track_set(&Op::SetTrack { id: "voice".into(), instrument: None, preset: Some("soft".into()), gain: None, pan: None, mute: None }).expect("set");
        assert_eq!(on.rig.tracks.iter().find(|t| t.id == "voice").and_then(|t| t.preset.as_deref()), Some("soft"));
        let off = on.track_set(&Op::SetTrack { id: "voice".into(), instrument: None, preset: Some(String::new()), gain: None, pan: None, mute: None }).expect("clear");
        let t = off.rig.tracks.iter().find(|t| t.id == "voice").expect("the track");
        assert_eq!((&t.preset, &t.preset_pin), (&None, &None));
    }

    /// the Creator's body slot's change (#1146): the model set with the body's height and pores kept, the body off on
    /// none or "", a path that is no .glb refused – and the change on no other document
    #[test]
    fn a_body_is_set_kept_and_taken_off() {
        let b = catpope();
        let with = b.body_set(Some("characters/catpope/coat.glb")).expect("set");
        assert_eq!(with.rig.body.as_ref().map(|b| b.model.as_str()), Some("characters/catpope/coat.glb"));
        let mut tall = with.clone();
        tall.rig.body.as_mut().unwrap().height = Some(1.8);
        let again = tall.body_set(Some("characters/catpope/hat.glb")).expect("set again");
        let body = again.rig.body.as_ref().expect("a body");
        assert_eq!((body.model.as_str(), body.height), ("characters/catpope/hat.glb", Some(1.8)));
        assert_eq!(again.body_set(None).expect("off").rig.body, None);
        assert_eq!(with.body_set(Some("")).expect("empty off").rig.body, None);
        assert!(b.body_set(Some("../coat.glb")).unwrap_err().contains("no .glb path"));
        with.play(None, None).expect("it plays");
        let mut inst = Doc::Instruments(b.instruments[0].clone());
        assert!(inst.apply(&Op::SetBody { model: None }, &b.library()).unwrap_err().contains("rig"), "a body is its rig's");
    }

    /// the Creator's "New policy" attach (#1146): the module set with the policy's seed and values kept, the module's
    /// descriptor carried in the bundle like a new track's, the policy off on none or "", a bad module id refused – and
    /// the change on no other document
    #[test]
    fn a_policy_is_attached_kept_and_taken_off() {
        let b = catpope();
        let face = b.rig.describe(&b.library()).expect("the face");
        let d = super::super::template::rig_policy_descriptor(&face, "catpope_rig");
        let with = b.policy_set(Some("catpope_rig"), Some(&d)).expect("attach");
        let policy = with.rig.policy.as_ref().expect("a policy");
        assert_eq!(policy.module, "catpope_rig");
        assert!(with.modules.iter().any(|x| &*x.name == "catpope_rig"), "the descriptor rides along");
        let mut tuned = with.clone();
        let p = tuned.rig.policy.as_mut().unwrap();
        p.seed = Some(7);
        p.values.insert("heat".into(), 0.3);
        let again = tuned.policy_set(Some("catpope_next"), None).expect("attach again");
        let policy = again.rig.policy.as_ref().expect("a policy");
        assert_eq!((policy.module.as_str(), policy.seed, policy.values.get("heat").copied()), ("catpope_next", Some(7), Some(0.3)));
        assert_eq!(with.policy_set(None, None).expect("off").rig.policy, None);
        assert_eq!(with.policy_set(Some(""), None).expect("empty off").rig.policy, None);
        assert!(b.policy_set(Some("not an id"), None).unwrap_err().contains("module id"));
        assert_eq!(b.policy_set(Some("catpope_rig"), Some(&d)).expect("attach").rig.tracks, b.rig.tracks, "the rig alone");
        let mut inst = Doc::Instruments(b.instruments[0].clone());
        assert!(inst.apply(&Op::SetPolicy { module: None }, &b.library()).unwrap_err().contains("rig"), "a policy is its rig's");
    }

    #[test]
    fn a_cable_between_tracks_lands_in_the_rig() {
        let b = catpope();
        let next = b.connected("voice:voice.out", "drone:mix.in3").expect("between tracks");
        assert_eq!(next.rig.routes.len(), b.rig.routes.len() + 1);
        assert_eq!(next.instruments, b.instruments);
    }

    #[test]
    fn a_cut_goes_to_the_home_of_the_cable() {
        let b = catpope();
        let home = Home::Instrument { track: "voice".into() };
        let next = b.cut("voice:melody.cv", "voice:voice.cv", &home).expect("the instrument's link");
        assert_ne!(next.instruments, b.instruments);
        let drawn = b.connected("voice:voice.out", "drone:mix.in3").expect("drawn");
        let back = drawn.cut("voice:voice.out", "drone:mix.in3", &Home::Route { index: 0 }).expect("the route");
        assert_eq!(back.rig.routes, b.rig.routes);
    }

    #[test]
    fn what_no_gesture_may_change_says_so() {
        let b = catpope();
        assert!(b.cut("a:b.c", "d:e.f", &Home::Compiled).expect_err("compiled").contains("cannot be cut"));
        assert!(b.cut("a:b.c", "d:e.f", &Home::Bound).expect_err("bound").contains("cannot be cut"));
        assert!(b.cut("a:b.c", "a:e.f", &Home::Preset { track: "a".into(), preset: "p".into() }).expect_err("preset").contains("edit the preset"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rig::Bundle;

    const SET: &str = r#"
        [rig]
        subject = "character.two"
        track = [{ id = "a", instrument = "sway" }, { id = "b", instrument = "tone" }]
        route = [{ from = "a:lfo.out", to = "b:osc.freq", scale = 20.0 }]
        sticks = [["b:osc.freq", "a:lfo.rate"], ["", ""]]
        [rig.moods.sad]
        presets = { b = "tone.low" }
        values = { "b:osc.gain" = 0.05, "a:lfo.rate" = 0.2 }
        [[instrument]]
        id = "sway"
        kind = "pad"
        node = [{ id = "lfo", kind = "lfo", rate = 0.5 }, { id = "lfo2", kind = "lfo" }, { id = "o", kind = "osc", gain = 0.0 }]
        out = "o"
        expose = [{ path = "lfo.rate" }]
        [[instrument]]
        id = "tone"
        kind = "pad"
        node = [{ id = "osc", kind = "osc", freq = 110.0 }]
        out = "osc"
        expose = [{ path = "osc.freq" }]
        [[preset]]
        id = "tone.low"
        instrument = "tone"
        values = { "osc.freq" = 55.0 }
    "#;

    fn set() -> (Bundle, Library) {
        let b: Bundle = toml::from_str(SET).unwrap();
        let lib = b.library();
        (b, lib)
    }

    fn connect(from: &str, to: &str) -> Op {
        Op::Connect { from: from.into(), to: to.into(), scale: 1.0, offset: 0.0 }
    }

    #[test]
    fn a_rigs_cables_are_its_routes_and_a_control_input_takes_one() {
        let (b, lib) = set();
        let mut d = Doc::Rigs(Box::new(b.rig.clone()));
        let routes = |d: &Doc| if let Doc::Rigs(r) = d { r.routes.iter().map(|x| format!("{} → {}", x.from, x.to)).collect::<Vec<_>>() } else { unreachable!() };
        d.apply(&connect("a:lfo.out", "being:glow"), &lib).unwrap();
        assert_eq!(routes(&d), ["a:lfo.out → b:osc.freq", "a:lfo.out → being:glow"]);
        // another cable into the same control input replaces it
        d.apply(&connect("a:lfo2.out", "b:osc.freq"), &lib).unwrap();
        assert_eq!(routes(&d), ["a:lfo.out → being:glow", "a:lfo2.out → b:osc.freq"]);
        d.apply(&Op::Disconnect { to: "being:glow".into(), from: None }, &lib).unwrap();
        assert_eq!(routes(&d), ["a:lfo2.out → b:osc.freq"]);
        assert!(d.apply(&Op::Disconnect { to: "being:glow".into(), from: None }, &lib).unwrap_err().contains("no route into"));
        for (from, to, says) in [
            ("a:lfo.out", "a:o.freq", "inside a track"),
            ("/deck:left/scene:x/character:two/a:lfo.out", "b:osc.freq", "leaves the rig"),
            ("nobody:x.y", "b:osc.freq", "no track 'nobody'"),
            ("a:lfo.out", "b:@gain", "is not a port"),
        ] {
            let e = d.apply(&connect(from, to), &lib).unwrap_err();
            assert!(e.contains(says), "{from} → {to}: {e}");
        }
        assert_eq!(routes(&d), ["a:lfo2.out → b:osc.freq"], "a refused op changes nothing");
        assert!(d.apply(&Op::AddNode { id: "x".into(), kind: "osc".into(), params: Default::default() }, &lib).unwrap_err().contains("tracks, not nodes"));
        // the result is a rig like any: checked and played
        let Doc::Rigs(r) = d else { unreachable!() };
        r.check(&lib).unwrap();
        let b2 = Bundle { rig: *r, ..b };
        b2.play(None, None).unwrap();
    }

    #[test]
    fn a_track_comes_and_goes_with_its_routes_variants_and_sticks() {
        let (b, lib) = set();
        let mut d = Doc::Rigs(Box::new(b.rig));
        d.apply(&Op::AddTrack { id: "c".into(), instrument: "tone".into(), preset: Some("tone.low".into()) }, &lib).unwrap();
        assert!(d.apply(&Op::AddTrack { id: "c".into(), instrument: "tone".into(), preset: None }, &lib).unwrap_err().contains("there already"));
        assert!(d.apply(&Op::AddTrack { id: "d".into(), instrument: "kazoo".into(), preset: None }, &lib).unwrap_err().contains("unknown instrument"));
        assert!(d.apply(&Op::AddTrack { id: "bad.id".into(), instrument: "tone".into(), preset: None }, &lib).unwrap_err().contains("not a track id"));
        d.apply(&connect("c:osc.out", "being:pulse"), &lib).unwrap();
        d.apply(&Op::RemoveTrack { id: "b".into() }, &lib).unwrap();
        let Doc::Rigs(r) = &d else { unreachable!() };
        assert_eq!(r.tracks.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["a", "c"]);
        assert_eq!(r.routes.iter().map(|x| x.to.as_str()).collect::<Vec<_>>(), ["being:pulse"], "b's route went with it");
        let sad = &r.moods["sad"];
        assert!(sad.presets.is_empty() && sad.values.keys().eq(["a:lfo.rate"]), "{sad:?}");
        assert_eq!(r.sticks.as_ref().unwrap()[0], ["", "a:lfo.rate"]);
        r.check(&lib).unwrap();
        assert!(d.apply(&Op::RemoveTrack { id: "b".into() }, &lib).unwrap_err().contains("no track 'b'"));
    }

    /// #477: a far world node's address set on its instrument; the world node's own reading refuses what it cannot take
    #[test]
    fn a_far_world_nodes_address_is_set_on_its_instrument() {
        let (b, lib) = set();
        let mut d = Doc::Instruments(b.instruments[1].clone());
        let far = toml::toml! { source = "far" address = "/deck:pc/scene:demo/character:catpope/analog:seq.notes" listen = ["music.note"] };
        d.apply(&Op::AddNode { id: "in".into(), kind: "world".into(), params: far.clone() }, &lib).unwrap();
        let set = |address: &str| Op::SetAddress { node: "in".into(), address: address.into() };
        d.apply(&set("/deck:pc/scene:demo/item:incense/analog:seq.notes"), &lib).unwrap();
        let Doc::Instruments(i) = &d else { unreachable!() };
        assert_eq!(i.nodes.iter().find(|n| n.id == "in").unwrap().params["address"].as_str(), Some("/deck:pc/scene:demo/item:incense/analog:seq.notes"));
        for (op, says) in [(set("analog:seq.notes"), "names no place"), (set("character:catpope.human/x:y.z"), "'.'"), (Op::SetAddress { node: "osc".into(), address: "item:x/a:b.c".into() }, "no world node"), (Op::SetAddress { node: "nobody".into(), address: "item:x/a:b.c".into() }, "no node")] {
            let e = d.apply(&op, &lib).unwrap_err();
            assert!(e.contains(says), "{op:?}: {e}");
        }
        let Doc::Instruments(i) = &d else { unreachable!() };
        assert_eq!(i.nodes.iter().find(|n| n.id == "in").unwrap().params["address"].as_str(), Some("/deck:pc/scene:demo/item:incense/analog:seq.notes"), "a refused op changes nothing");
        assert!(Doc::Rigs(Box::new(b.rig.clone())).apply(&set("item:x/a:b.c"), &lib).unwrap_err().contains("edit the track's instrument"));
    }

    #[test]
    fn an_instrument_gains_and_loses_nodes_and_cables() {
        let (b, lib) = set();
        let mut d = Doc::Instruments(b.instruments[1].clone());
        let links = |d: &Doc| if let Doc::Instruments(i) = d { i.links.iter().map(|l| format!("{} → {}", l.from, l.to)).collect::<Vec<_>>() } else { unreachable!() };
        d.apply(&Op::AddNode { id: "wob".into(), kind: "lfo".into(), params: toml::toml! { rate = 3.0 }.clone() }, &lib).unwrap();
        d.apply(&connect("wob", "osc.freq"), &lib).unwrap();
        d.apply(&Op::AddNode { id: "wob2".into(), kind: "lfo".into(), params: Default::default() }, &lib).unwrap();
        d.apply(&connect("wob2.out", "osc.freq"), &lib).unwrap();
        assert_eq!(links(&d), ["wob2.out → osc.freq"], "a control input takes one cable");
        d.apply(&connect("wob", "osc.gain"), &lib).unwrap();
        d.apply(&Op::RemoveNode { id: "wob2".into() }, &lib).unwrap();
        assert_eq!(links(&d), ["wob → osc.gain"], "its cable went with it");
        for (op, says) in [
            (Op::AddNode { id: "wob".into(), kind: "lfo".into(), params: Default::default() }, "there already"),
            (Op::AddNode { id: "z".into(), kind: "blender".into(), params: Default::default() }, "unknown kind"),
            (connect("nobody", "osc.gain"), "no node 'nobody'"),
            (connect("a:wob.out", "osc.gain"), "node.port"),
            (Op::RemoveNode { id: "nobody".into() }, "no node"),
            (Op::AddTrack { id: "t".into(), instrument: "tone".into(), preset: None }, "nodes, not tracks"),
        ] {
            assert!(d.apply(&op, &lib).unwrap_err().contains(says), "{op:?}");
        }
        d.apply(&Op::AddNode { id: "m".into(), kind: "module:nobody".into(), params: Default::default() }, &lib).unwrap();
        let Doc::Instruments(i) = &d else { unreachable!() };
        assert_eq!(i.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["osc", "wob", "m"]);
        let mut d2 = d.clone();
        d2.apply(&Op::RemoveNode { id: "osc".into() }, &lib).unwrap();
        let Doc::Instruments(i2) = &d2 else { unreachable!() };
        assert!(i2.out.is_none() && i2.links.is_empty() && i2.expose.is_empty(), "the out, its cables and its exposed params went with it");
    }

    #[test]
    fn a_preset_reroutes_and_unlinks() {
        let (b, lib) = set();
        let mut d = Doc::Presets(b.presets[0].clone());
        assert!(d.apply(&connect("a:osc.out", "osc.gain"), &lib).unwrap_err().contains("node.port ends"));
        let (mut sway, lib2) = {
            let b2: Bundle = toml::from_str(&SET.replace("instrument = \"tone\"\n        values = { \"osc.freq\" = 55.0 }", "instrument = \"sway\"")).unwrap();
            (Doc::Presets(b2.presets[0].clone()), b2.library())
        };
        sway.apply(&connect("lfo", "o.gain"), &lib2).unwrap();
        sway.apply(&Op::Disconnect { to: "o.gain".into(), from: None }, &lib2).unwrap();
        assert!(sway.apply(&Op::Disconnect { to: "o.gain".into(), from: None }, &lib2).unwrap_err().contains("no link into"));
        assert!(d.apply(&Op::AddNode { id: "x".into(), kind: "osc".into(), params: Default::default() }, &lib).unwrap_err().contains("values and re-routes"));
        let Doc::Presets(p) = &sway else { unreachable!() };
        assert!(p.links.is_empty() && p.unlink.is_empty());
    }

    #[test]
    fn used_by_names_every_track_that_plays_an_instrument() {
        let (b, _) = set();
        let mut other = b.rig.clone();
        other.subject = "character.other".into();
        let rigs = [b.rig.clone(), other];
        assert_eq!(used_by(&rigs, "tone"), [("character.two".to_string(), "b".to_string()), ("character.other".to_string(), "b".to_string())]);
        assert!(used_by(&rigs, "kazoo").is_empty());
    }

    /// the text view: the core rigs' documents through TOML and back are the same documents
    #[test]
    fn documents_round_trip_through_toml() {
        let b = Bundle::core("character.catpope").unwrap().unwrap();
        let docs = [Doc::Rigs(Box::new(b.rig.clone())), Doc::Instruments(b.instruments[0].clone()), Doc::Presets(b.presets[1].clone())];
        for d in docs {
            let text = d.to_toml().unwrap();
            assert!(text.contains(d.id()), "{text}");
            let back = Doc::from_toml(d.kind(), &text).unwrap_or_else(|e| panic!("{e}\n{text}"));
            assert_eq!(back, d, "{text}");
        }
        assert!(Doc::from_toml("rigs", "subject = 1").unwrap_err().starts_with("rigs: "));
        assert!(Doc::from_toml("items", "").unwrap_err().contains("unknown kind"));
    }

    #[test]
    fn the_hosts_forms() {
        let (b, _) = set();
        let rig = serde_json::to_value(&b.rig).unwrap();
        let req = serde_json::json!({ "kind": "rigs", "document": rig, "op": { "op": "disconnect", "to": "b:osc.freq" } }).to_string();
        let out: serde_json::Value = serde_json::from_str(&edit_json(&req).unwrap()).unwrap();
        assert_eq!(out["kind"], "rigs");
        assert!(out["document"].get("route").is_none(), "{out}");
        let text: serde_json::Value = serde_json::from_str(&to_toml_json(&serde_json::json!({ "kind": "rigs", "document": out["document"] }).to_string()).unwrap()).unwrap();
        assert!(text["toml"].as_str().unwrap().starts_with("subject = \"character.two\""), "{text}");
        let back: serde_json::Value = serde_json::from_str(&from_toml_json(&serde_json::json!({ "kind": "rigs", "toml": text["toml"] }).to_string()).unwrap()).unwrap();
        assert_eq!(back["document"]["subject"], "character.two");
        assert!(edit_json("{}").is_err());
    }
}
