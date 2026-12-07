//! scene-content's rigs (#271, server docs/API.md "Library") → a `Bundle` per character / item. The answer names each
//! holder's rig as `{ id, version, data, instruments: [ids], presets: [ids] }` and holds every instrument / preset once
//! in its top-level maps (`{ id, version, data }`, presets with their ancestors); `version` = 16 hex of the stored data's
//! SHA-256, what a deck's cache compares. The data stays JSON here until a bundle is built, so one broken rig never
//! hides the others, and a cache can store the entries as they came (deck/native sync, shared/live-deck). A code rig
//! (#408) also names its policy module in `modules: [id]`; the top-level `modules` map (only there when a rig has one)
//! holds the module's descriptor as `data`, filed as `module:<id>`'s id.
use super::Bundle;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    pub id: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_version: Option<String>,
}

impl Pin {
    pub fn selector(&self, kind: &str) -> String {
        format!("{kind}:{}", self.key())
    }

    pub fn key(&self) -> String {
        format!("{}@{}", self.id, self.version)
    }
}

/// A module's immutable build identity and its download URL.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Wasm {
    pub hash: String,
    pub url: String,
}

impl Wasm {
    pub fn name(&self, id: &str) -> String {
        format!("{id}@{}", self.hash)
    }

    fn register(&self, data: &Value, id: &str) -> Result<()> {
        let desc: deck_catalog::Descriptor = serde_json::from_value(data.clone())?;
        if desc.name != id || !super::build::is_hash(&self.hash) {
            bail!("module {id}: its descriptor or build hash does not match");
        }
        crate::modreg::register(&self.name(id), &crate::modreg::ModuleDef::of(&desc));
        Ok(())
    }
}

/// One stored definition as served: its id, its version, its data (an `Instrument` / `Preset`).
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stored {
    pub id: String,
    pub version: String,
    pub data: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wasm: Option<Wasm>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modules: BTreeMap<String, Stored>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<Box<Stored>>,
}

impl Stored {
    fn pin(&self) -> Pin {
        Pin { id: self.id.clone(), version: self.version.clone(), bundle_version: self.bundle_version.clone() }
    }

    pub fn instrument(&self) -> Result<super::Instrument> {
        let mut document: super::Instrument = serde_json::from_value(self.data.clone())?;
        anyhow::ensure!(document.id == self.id, "instrument '{}' is filed as '{}'", document.id, self.id);
        bind_nodes(&mut document.nodes, |pin| self.modules.get(&pin.key())).with_context(|| format!("instrument {}", self.id))?;
        Ok(document)
    }

    fn preset_book(&self) -> Result<super::PresetBook> {
        let mut book = super::PresetBook::default();
        let mut entry = Some(self);
        while let Some(stored) = entry {
            let preset: super::Preset = serde_json::from_value(stored.data.clone())?;
            anyhow::ensure!(preset.id == stored.id, "preset '{}' is filed as '{}'", preset.id, stored.id);
            anyhow::ensure!(
                preset.parent.as_deref() == stored.parent.as_ref().map(|parent| parent.id.as_str()),
                "preset '{}' is missing its exact parent", preset.id
            );
            book.presets.insert(preset.id.clone(), preset);
            entry = stored.parent.as_deref();
        }
        Ok(book)
    }
}

/// The exact definitions a bundle carries alongside its ordinary catalog lookups.
/// Keys are catalog id and version. Track and preset documents keep their authored ids.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", schemars(rename = "PlacementScope"))]
pub struct Scope {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub instruments: BTreeMap<String, Stored>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub presets: BTreeMap<String, Stored>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub modules: BTreeMap<String, Stored>,
}

impl Scope {
    pub fn is_empty(&self) -> bool {
        self.instruments.is_empty() && self.presets.is_empty() && self.modules.is_empty()
    }

    pub fn builds(&self) -> impl Iterator<Item = &Wasm> {
        self.modules.values().chain(self.instruments.values().flat_map(|i| i.modules.values())).filter_map(|m| m.wasm.as_ref())
    }

    pub(crate) fn bind(&self, library: &mut super::Library) {
        for (id, instrument) in &mut library.instruments {
            if instrument.nodes.iter().any(|node| node.params.contains_key("module_pin")) {
                if let Err(why) = bind_nodes(&mut instrument.nodes, |pin| self.modules.get(&pin.key())) {
                    library.invalid_instruments.insert(id.clone(), format!("{why:#}"));
                }
            }
        }
        library.exact_instruments = self.instruments.iter().map(|(key, item)| {
            (key.clone(), (item.pin(), item.instrument().map_err(|why| format!("{why:#}"))))
        }).collect();
        library.exact_presets = self.presets.iter().map(|(key, item)| {
            (key.clone(), (item.pin(), item.preset_book().map_err(|why| format!("{why:#}"))))
        }).collect();
    }
}

/// A holder's rig as served: the stored `Rig` and the ids of what it names in the top-level maps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: String,
    pub version: String,
    pub data: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<Box<SceneRigs>>,
    #[serde(default)]
    pub instruments: Vec<String>,
    #[serde(default)]
    pub presets: Vec<String>,
    /// a code rig's policy module (#414): the id of its entry in the answer's `modules` – absent for a declarative rig
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<String>,
    /// the rig's presets (`RigPreset` documents), absent when it has none
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rig_presets: Vec<Value>,
}

/// a character or item of the answer: only its rig matters here (portraits, look … are the caller's)
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Holder {
    #[serde(default)]
    pub rig: Option<Entry>,
}

fn requested_pin(kind: &str, value: &Value) -> Option<String> {
    let pin: Pin = serde_json::from_value(value.clone()).ok()?;
    (safe_id(&pin.id) && pin.version.len() == 16 && pin.version.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
        .then(|| pin.selector(kind))
}

pub fn catalog_selectors<'a>(rigs: impl IntoIterator<Item = &'a Value>, instruments: &[Value]) -> Vec<String> {
    let mut keys = std::collections::BTreeSet::new();
    for doc in rigs {
        for track in doc.get("track").and_then(Value::as_array).into_iter().flatten() {
            for kind in ["instrument", "preset"] {
                keys.extend(track.get(format!("{kind}_pin")).and_then(|pin| requested_pin(kind, pin)));
            }
        }
    }
    for instrument in instruments {
        for node in instrument.get("node").and_then(Value::as_array).into_iter().flatten() {
            keys.extend(node.get("module_pin").and_then(|pin| requested_pin("module", pin)));
        }
    }
    keys.into_iter().collect()
}

/// The rig part of scene-content's answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneRigs {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub placements: BTreeMap<String, Value>,
    #[serde(default)]
    pub characters: BTreeMap<String, Holder>,
    #[serde(default)]
    pub items: BTreeMap<String, Holder>,
    #[serde(default)]
    pub instruments: BTreeMap<String, Stored>,
    #[serde(default)]
    pub presets: BTreeMap<String, Stored>,
    /// the policy modules of the code rigs, once each: `data` = the module's descriptor (`Bundle.module`, #414); only
    /// there when a rig of the answer has a policy
    #[serde(default)]
    pub modules: BTreeMap<String, Stored>,
}

/// a rig subject → the kind and id scene-content is asked with (`character.catpope.pope` → `catpope-pope`)
pub fn asked(subject: &str) -> Option<(&str, String)> {
    let (kind, rest) = subject.split_once('.')?;
    match kind {
        "character" => Some((kind, rest.replacen('.', "-", 1))),
        "item" => Some((kind, rest.to_string())),
        _ => None,
    }
}

/// an id a cache may use as a file name: letters, digits, `.`, `_`, `-`, not starting with a dot
pub fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 160 && !id.starts_with('.') && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

impl SceneRigs {
    pub fn parse_json(text: &str) -> Result<SceneRigs> {
        serde_json::from_str(text).context("scene-content's answer is not valid JSON for its rigs")
    }

    /// the rig of the asked character (the id as asked: `catpope`, `plf`, `catpope-regular`), if the answer has one
    pub fn character(&self, id: &str) -> Option<&Entry> {
        self.characters.get(id)?.rig.as_ref()
    }

    pub fn item(&self, id: &str) -> Option<&Entry> {
        self.items.get(id)?.rig.as_ref()
    }

    /// every rig of the answer: (`characters` / `items`, the asked id, the entry)
    pub fn rigs(&self) -> impl Iterator<Item = (&'static str, &str, &Entry)> {
        self.characters
            .iter()
            .filter_map(|(k, h)| Some(("characters", k.as_str(), h.rig.as_ref()?)))
            .chain(self.items.iter().filter_map(|(k, h)| Some(("items", k.as_str(), h.rig.as_ref()?))))
    }

    /// The rig `subject` (`character.catpope`, `character.catpope.pope`, `item.incense_burner`) plays on a deck – the one
    /// rule the decks' loader and the API's publish check share: the answer's entry filed as it, else the asked
    /// character's or item's (a persona's rig is its character's when it has none), else the deck's core rig, else for a
    /// character the default character rig (`Bundle::core_or_default`); none = it stands silent.
    pub fn played(&self, subject: &str, version: Option<&str>) -> Option<Bundle> {
        match version {
            Some(version) => self.exact(subject, version),
            None => self.served(subject).or_else(|| Bundle::core_or_default(subject).and_then(Result::ok)),
        }
    }

    pub fn exact(&self, subject: &str, version: &str) -> Option<Bundle> {
        self.exact_result(subject, version).ok()
    }

    fn exact_result(&self, subject: &str, version: &str) -> Result<Bundle> {
        let key = format!("rig:{subject}@{version}");
        if let Some(value) = self.placements.get(&key) {
            let entry: Entry = serde_json::from_value(value.clone())?;
            anyhow::ensure!(entry.id == subject && entry.version == version, "{key} has the wrong identity");
            return self.bundle(&entry);
        }
        let entry = self.rigs().map(|(_, _, e)| e).find(|e| e.id == subject && e.version == version)
            .with_context(|| format!("{key} is missing"))?;
        self.bundle(entry)
    }

    pub fn check_rigs(&self, doc: &crate::scene_document::SceneDocument) -> Result<()> {
        for (i, holder) in doc.holders.iter().enumerate() {
            if let Some((id, version)) = holder.rig.as_ref().and_then(|pin| Some((pin.subject()?, pin.version.as_deref()?))) {
                self.exact_result(id, version).map_err(|why| {
                    let why = format!("{why:#}");
                    let join = if why.starts_with('/') { "" } else { ": " };
                    anyhow::anyhow!("/holder/{i}/rig{join}{why}")
                })?;
            }
        }
        Ok(())
    }

    /// The exact builds of the scene's own module nodes, installed under names that include the wasm hash.
    pub fn bind_modules(&self, doc: &mut crate::scene_document::SceneDocument) -> Result<()> {
        let modules = self.placements.iter().filter(|(key, _)| key.starts_with("module:"))
            .map(|(key, entry)| Ok((key.clone(), serde_json::from_value::<Stored>(entry.clone())?)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        bind_nodes(&mut doc.nodes, |pin| modules.get(&pin.selector("module")))
    }

    /// the rig `subject` from the answer alone: the entry filed as it, else the asked character's or item's
    pub fn served(&self, subject: &str) -> Option<Bundle> {
        let entry = self.rigs().map(|(_, _, e)| e).find(|e| e.id == subject).or_else(|| {
            let (kind, id) = asked(subject)?;
            if kind == "character" { self.character(&id) } else { self.item(&id) }
        })?;
        self.bundle(entry).ok()
    }

    /// `entry` with what it names from the answer's maps, as a bundle (unknown fields refused, a missing one named)
    pub fn bundle(&self, entry: &Entry) -> Result<Bundle> {
        let source = entry.content.as_deref().unwrap_or(self);
        bundle_of(entry, |id| source.instruments.get(id).cloned(), |id| source.presets.get(id).cloned(), |id| source.modules.get(id).cloned())
    }
}

/// A bundle from a rig entry and a lookup for what it names (the answer's maps, or a cache's files): each named
/// instrument / preset / policy module (its descriptor) must be there and carry the id it is filed under.
pub fn bundle_of(
    entry: &Entry,
    instrument: impl Fn(&str) -> Option<Stored>,
    preset: impl Fn(&str) -> Option<Stored>,
    module: impl Fn(&str) -> Option<Stored>,
) -> Result<Bundle> {
    let lookup = |what: &str, id: &str, get: &dyn Fn(&str) -> Option<Stored>| -> Result<Stored> {
        match get(id) {
            Some(s) if s.id == id => Ok(s),
            Some(s) => bail!("rig '{}': {what} '{id}' is filed as '{}'", entry.id, s.id),
            None => bail!("rig '{}' names the {what} '{id}', which is not there", entry.id),
        }
    };
    let pick = |what: &str, ids: &[String], get: &dyn Fn(&str) -> Option<Stored>| -> Result<Vec<Value>> {
        ids.iter().map(|id| lookup(what, id, get).map(|s| s.data)).collect()
    };
    let mut b: Bundle = serde_json::from_value(serde_json::json!({
        "rig": entry.data,
        "instrument": entry.instruments.iter().filter(|id| !id.contains('@')).map(|id| {
            lookup("instrument", id, &instrument)?.instrument()
        }).collect::<Result<Vec<_>>>()?,
        "preset": pick("preset", &entry.presets.iter().filter(|id| !id.contains('@')).cloned().collect::<Vec<_>>(), &preset)?,
        "module": pick("module", &entry.modules, &module)?,
        "rig_preset": entry.rig_presets,
    })).with_context(|| format!("rig '{}' is not a valid bundle", entry.id))?;
    if b.rig.subject != entry.id {
        bail!("rig '{}' carries the subject '{}'", entry.id, b.rig.subject);
    }
    for (index, track) in b.rig.tracks.iter().enumerate() {
        for (what, pin, name, stored, scope) in [
            ("instrument", track.instrument_pin.as_ref(), Some(track.instrument.as_str()), &instrument as &dyn Fn(&str) -> Option<Stored>, &mut b.placements.instruments),
            ("preset", track.preset_pin.as_ref(), track.preset.as_deref(), &preset as &dyn Fn(&str) -> Option<Stored>, &mut b.placements.presets),
        ] {
            let Some(pin) = pin else { continue };
            let key = pin.key();
            let item = stored(&key).or_else(|| stored(&pin.id)); // round 1 kept the exact entry under its bare id
            let item = item.filter(|item| name == Some(pin.id.as_str()) && matches_pin(pin, item))
                .with_context(|| format!("/track/{index}/{what}: {key} is missing"))?;
            scope.insert(key, item);
        }
    }
    Ok(b)
}

fn matches_pin(pin: &Pin, entry: &Stored) -> bool {
    pin.id == entry.id && pin.version == entry.version && pin.bundle_version == entry.bundle_version
}

pub(crate) fn bind_nodes<'a>(nodes: &mut [crate::scene::NodeDef], lookup: impl Fn(&Pin) -> Option<&'a Stored>) -> Result<()> {
    for (index, node) in nodes.iter_mut().enumerate() {
        node.params.remove("module_build");
        let at = || format!("/node/{index}/module_pin");
        let Some(pin) = node.module_pin().with_context(at)? else { continue };
        let module = lookup(&pin).with_context(|| format!("{}: {} is missing", at(), pin.key()))?;
        bind_node(node, &pin, module).with_context(at)?;
    }
    Ok(())
}

fn bind_node(node: &mut crate::scene::NodeDef, pin: &Pin, entry: &Stored) -> Result<()> {
    if !matches_pin(pin, entry) || node.kind.strip_prefix(crate::modreg::PREFIX) != Some(pin.id.as_str()) {
        bail!("node '{}': the module pin does not match its catalog entry", node.id);
    }
    let wasm = entry.wasm.as_ref().context("the pinned module has no build")?;
    wasm.register(&entry.data, &entry.id)?;
    node.kind = format!("{}{}", crate::modreg::PREFIX, wasm.name(&entry.id));
    node.params.remove("module_pin");
    node.params.insert("module_build".into(), toml::Value::try_from(wasm)?);
    Ok(())
}

/// scene-content's answer → the bundle of one holder as JSON (`group` = `characters` / `items`), empty when it has no
/// rig – the wasm boundary's form (deck/space-web `scene_rig`)
pub fn scene_rig_json(answer: &str, group: &str, id: &str) -> Result<String> {
    let rigs = SceneRigs::parse_json(answer)?;
    let entry = match group {
        "characters" => rigs.character(id),
        "items" => rigs.item(id),
        _ => bail!("no group '{group}' (characters, items)"),
    };
    match entry {
        Some(e) => Ok(serde_json::to_string(&rigs.bundle(e)?)?),
        None => Ok(String::new()),
    }
}
