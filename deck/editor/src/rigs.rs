//! Build's rigs on the server (research/NATIVE-EDITOR-GUI.md §5 "How the two sides share data"): the open toon's rigs
//! from the catalog (`GET /api/catalog/docs/rigs`, and the instruments, presets and modules a rig names), one opened as
//! the core makes a bundle of it (`rig::assign::catalog_bundle`), saving itself (autosave.rs) as a new draft version on
//! the version it was opened at. What the server has not got is the rig's outbox entry (autosave.rs), its difference written at
//! every edit: sent when the rig opens on the version it was made on, offered when the server's differs. Every ask runs
//! on a thread; the UI polls.
use crate::autosave::{self, Autosave, Outbox};
use crate::show::api::{Api, Refusal};
use crate::{toon, wires};
use deck_kit::editor::typeahead::Item;
use deck_space::rig::{assign, rig_preset, Bundle, Hold, Instrument, Preset, PresetBook, Rig, RigPreset, Track};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

/// what a save names itself in the history
const MESSAGE: &str = "deck editor";

/// one rig of the catalog's list
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub subject: String,
    /// its newest version; None: in the catalog without a version of its own
    pub latest: Option<u64>,
    /// the newest version is not published yet
    pub draft: bool,
    /// the toons it belongs to (`*`: none named)
    pub toons: Vec<String>,
    pub content: Value,
}

/// the catalog as a rig needs it: the rigs, the documents they name, each document's newest version
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    pub rigs: Vec<Entry>,
    pub instruments: Vec<Value>,
    pub presets: Vec<Value>,
    pub modules: Vec<Value>,
    pub placements: deck_space::placement_edit::Entries,
    /// the last known copies of deleted instrument presets the rigs still name
    pub last: Vec<Preset>,
    /// the rig presets that read (deck-space rig_preset.rs)
    pub rig_presets: Vec<RigPreset>,
    /// `instrument:<id>`, `preset:<id>`, `rig-preset:<id>` → its newest version: the base a save of a changed one names
    pub versions: BTreeMap<String, u64>,
    /// the platform factory's entries (`<kind>:<id>` → the bundle that installed it, #1142): the Library badges them
    pub factory: BTreeMap<String, Option<String>>,
}

/// a document the server accepted: its key, the version it got and the bytes sent, moved into the catalog together
pub type Accepted = (String, u64, Value);

/// a rig preset as the server has it: what the working state is compared with, and the version a save over it names
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    pub preset: RigPreset,
    pub version: Option<u64>,
}

/// What a preset act is for, held from the press to the server's answer: never a row's index or what is selected by then.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub rig: String,
    /// none: the rig's own PRESET line
    pub track: Option<String>,
    /// the preset on it, and the version a save over it names
    pub preset: Option<String>,
    pub pin: Option<deck_space::rig::content::Pin>,
    pub version: Option<u64>,
}

impl Target {
    /// the rig is the one open, and its track still there
    pub fn stands(&self, now: &Bundle) -> bool {
        now.rig.subject == self.rig && self.track.as_ref().is_none_or(|id| now.rig.tracks.iter().any(|t| &t.id == id))
    }

    /// the same place on the same preset (its version may have moved on)
    pub fn unchanged(&self, now: &Target) -> bool {
        (&self.rig, &self.track, &self.preset, &self.pin) == (&now.rig, &now.track, &now.preset, &now.pin)
    }

    /// a stored rig preset is the loaded one of the rig it was saved on, unless another was loaded there since
    pub fn settle(&self, loaded: &mut Option<Loaded>, saved: Loaded) {
        if loaded.as_ref().map(|l| &l.preset.id) == self.preset.as_ref() {
            *loaded = Some(saved);
        }
    }
}

/// an own instrument preset the server has: what it was saved from, and the track's working state it holds
pub struct SavedPreset {
    pub target: Target,
    snapshot: deck_space::rig::Resolved,
    pub preset: Preset,
}

impl SavedPreset {
    /// written over the preset its track plays, not a new one
    pub fn over(&self) -> bool {
        self.target.preset.as_ref() == Some(&self.preset.id)
    }

    /// what the working copy is made from now on: the preset as it was written
    pub fn rebase(&self, base: &mut Bundle) {
        base.presets.iter_mut().filter(|p| p.id == self.preset.id).for_each(|p| *p = self.preset.clone());
    }
}

/// a rig read from the server, before it takes the stage
pub struct Opened {
    pub subject: String,
    /// what it is the difference to, and what plays
    pub server: Bundle,
    pub plays: Bundle,
    at: Option<u64>,
    local: Option<Local>,
    /// unsaved changes are back with it
    back: bool,
}

fn entries(text: &str) -> Result<Vec<Value>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("the catalog's answer: {e}"))?;
    let list = v["entries"].as_array().ok_or("the catalog's answer has no entries")?;
    Ok(list.iter().filter(|e| e["removed"] != Value::Bool(true) && e["content"].is_object()).cloned().collect())
}

impl Catalog {
    /// the four answers of `/catalog/docs/<kind>` (rigs, instruments, presets, modules)
    pub fn parse(rigs: &str, instruments: &str, presets: &str, modules: &str) -> Result<Catalog, String> {
        let mut c = Catalog::default();
        let factory = |e: &Value, key: &str| (e["factory"] == Value::Bool(true)).then(|| (key.to_string(), e["bundle_version"].as_str().map(String::from)));
        for e in entries(rigs)? {
            let Some(subject) = e["id"].as_str() else { continue };
            let toons = e["toons"].as_array().map(|t| t.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            if let Some(f) = factory(&e, &format!("rig:{subject}")) {
                c.factory.insert(f.0, f.1);
            }
            c.rigs.push(Entry { subject: subject.to_string(), latest: e["latest"].as_u64(), draft: e["draft"] == Value::Bool(true), toons, content: e["content"].clone() });
        }
        for (kind, text, into) in [("instrument", instruments, &mut c.instruments), ("preset", presets, &mut c.presets), ("module", modules, &mut c.modules)] {
            for e in entries(text)? {
                if let (Some(id), Some(v)) = (e["id"].as_str(), e["latest"].as_u64()) {
                    c.versions.insert(format!("{kind}:{id}"), v);
                }
                if let Some(id) = e["id"].as_str() {
                    if let Some(f) = factory(&e, &format!("{kind}:{id}")) {
                        c.factory.insert(f.0, f.1);
                    }
                }
                into.push(e["content"].clone());
            }
        }
        c.rigs.sort_by(|a, b| a.subject.cmp(&b.subject));
        Ok(c)
    }

    /// the rig presets of `/catalog/docs/rig-presets` added (one that does not read is left out)
    pub fn with_rig_presets(mut self, text: &str) -> Result<Catalog, String> {
        for e in entries(text)? {
            if let (Some(id), Some(v)) = (e["id"].as_str(), e["latest"].as_u64()) {
                self.versions.insert(format!("rig-preset:{id}"), v);
            }
            if let Ok(p) = serde_json::from_value::<RigPreset>(e["content"].clone()) {
                self.rig_presets.push(p);
            }
        }
        Ok(self)
    }

    /// the catalog; no rig presets where the server has none yet (before its migration)
    pub fn fetch(api: &Api) -> Result<Catalog, String> {
        let mut c = Catalog::parse(&api.catalog("rigs")?, &api.catalog("instruments")?, &api.catalog("presets")?, &api.catalog("modules")?)?;
        let selectors = deck_space::rig::content::catalog_selectors(c.rigs.iter().map(|r| &r.content), &c.instruments);
        c.placements = api.placements(&selectors)?;
        c.remember(|id| api.last_preset(id));
        Ok(match api.catalog("rig-presets") {
            Ok(text) => c.clone().with_rig_presets(&text).unwrap_or(c),
            Err(_) => c,
        })
    }

    /// the last stored copies (`stored`) of the presets the rigs name and the list has not got, their parents too
    fn remember(&mut self, stored: impl Fn(&str) -> Option<Preset>) {
        let rigs: Vec<Rig> = self.rigs.iter().filter_map(|e| serde_json::from_value(e.content.clone()).ok()).collect();
        let mut asked = std::collections::BTreeSet::new();
        loop {
            let gone: Vec<String> = rigs.iter().flat_map(|r| self.gone(r)).filter(|g| !g.known).map(|g| g.preset).filter(|id| asked.insert(id.clone())).collect();
            if gone.is_empty() {
                return;
            }
            self.last.extend(gone.iter().filter_map(|id| stored(id)));
        }
    }

    /// this machine's copies of presets neither the list nor the server's history has
    fn know(&mut self, copies: Vec<Preset>) {
        for p in copies {
            if !self.lists(&p.id) && !self.last.iter().any(|q| q.id == p.id) {
                self.last.push(p);
            }
        }
    }

    /// whether the instrument preset `id` is in the list
    pub fn lists(&self, id: &str) -> bool {
        self.presets.iter().any(|v| v["id"] == id)
    }

    /// the deleted presets `rig` still names
    pub fn gone(&self, rig: &Rig) -> Vec<assign::Gone> {
        assign::gone_presets(rig, &self.presets, &self.last).1
    }

    /// the rig presets of `subject`: the factory ones first, then by name
    pub fn presets_of(&self, subject: &str) -> Vec<RigPreset> {
        rig_preset::of_rig(&self.rig_presets, subject).into_iter().cloned().collect()
    }

    /// a preset saved as `version`: the catalog has it now
    pub fn put_preset(&mut self, p: RigPreset, version: Option<u64>) {
        if let Some(v) = version {
            self.versions.insert(format!("rig-preset:{}", p.id), v);
        }
        match self.rig_presets.iter_mut().find(|q| q.id == p.id) {
            Some(q) => *q = p,
            None => self.rig_presets.push(p),
        }
    }

    /// An accepted document takes its place with its version, unless the catalog has a newer one.
    pub fn accept(&mut self, (key, version, content): Accepted) {
        if self.versions.get(&key).is_some_and(|v| *v > version) {
            return;
        }
        let Some((kind, id)) = key.split_once(':') else { return };
        let list = match kind {
            "instrument" => &mut self.instruments,
            "preset" => &mut self.presets,
            "rig" => {
                if let Some(e) = self.rigs.iter_mut().find(|e| e.subject == id && e.latest < Some(version)) {
                    (e.latest, e.draft, e.content) = (Some(version), true, content);
                }
                return;
            }
            _ => {
                if let Ok(p) = serde_json::from_value(content) {
                    self.put_preset(p, Some(version));
                }
                return;
            }
        };
        match list.iter_mut().find(|v| v["id"] == id) {
            Some(v) => *v = content,
            None => list.push(content),
        }
        self.versions.insert(key, version);
    }

    /// whether the catalog holds `content` for `key`, compared as the core reads both (a number's text form differs)
    fn holds(&self, key: &str, content: &Value) -> bool {
        fn read<T: serde::de::DeserializeOwned + PartialEq>(list: &[Value], id: &str, content: &Value) -> bool {
            let Ok(sent) = serde_json::from_value::<T>(content.clone()) else { return false };
            list.iter().filter(|v| v["id"] == id).any(|v| serde_json::from_value::<T>(v.clone()).is_ok_and(|had| had == sent))
        }
        match key.split_once(':') {
            Some(("instrument", id)) => read::<Instrument>(&self.instruments, id, content),
            Some(("preset", id)) => read::<Preset>(&self.presets, id, content),
            _ => false,
        }
    }

    /// the preset `id` as the server has it
    pub fn preset(&self, id: &str) -> Option<Preset> {
        self.presets.iter().filter(|v| v["id"] == id).find_map(|v| serde_json::from_value(v.clone()).ok())
    }

    /// the instrument `id` as the server has it
    pub fn instrument(&self, id: &str) -> Option<Instrument> {
        self.instruments.iter().filter(|v| v["id"] == id).find_map(|v| serde_json::from_value(v.clone()).ok())
    }

    /// `base` says what each working preset was made from: one that stands as the catalog has it was made from that
    pub fn rebase(&self, base: &mut Bundle, now: &Bundle) {
        for p in &mut base.presets {
            if let Some(working) = now.presets.iter().find(|w| w.id == p.id && *w != p) {
                if self.preset(&p.id).as_ref() == Some(working) {
                    *p = working.clone();
                }
            }
        }
    }

    pub fn rig(&self, subject: &str) -> Option<&Entry> {
        self.rigs.iter().find(|e| e.subject == subject)
    }

    /// The rigs `rig` carries (#1226 U2), as its play finds them (`deck_space::rig::Parts`): each attachment's subject →
    /// the catalog's bundle of it, with its own attachments filled the same way. A subject the catalog has not got is
    /// left out (the play says so in its notes); a loop stops at the subject already in the chain.
    pub fn parts_of(&self, rig: &Rig) -> BTreeMap<String, Bundle> {
        let mut parts = BTreeMap::new();
        let mut seen = std::collections::BTreeSet::from([rig.subject.clone()]);
        self.fill_parts(&rig.attached, &mut parts, &mut seen);
        parts
    }

    fn fill_parts(&self, attached: &[deck_space::rig::body::Attached], parts: &mut BTreeMap<String, Bundle>, seen: &mut std::collections::BTreeSet<String>) {
        for a in attached {
            let Some(subject) = a.subject() else { continue };
            if !seen.insert(subject.to_string()) {
                continue;
            }
            let Some(bundle) = self.rig(subject).and_then(|e| self.bundle(e.content.clone()).ok()) else { continue };
            let carried = bundle.rig.attached.clone();
            parts.insert(subject.to_string(), bundle);
            self.fill_parts(&carried, parts, seen);
        }
    }

    /// the rig's document with what it names from the catalog, as the core bundles it; a deleted preset plays as last known
    pub fn bundle(&self, content: Value) -> Result<Bundle, String> {
        let rig: Rig = serde_json::from_value(content).map_err(|e| format!("the rig does not read: {e}"))?;
        let (stand, _) = assign::gone_presets(&rig, &self.presets, &self.last);
        let mut presets = std::borrow::Cow::Borrowed(&self.presets);
        if !stand.is_empty() {
            presets.to_mut().extend(stand.iter().filter_map(|p| serde_json::to_value(p).ok()));
        }
        let mut b = assign::catalog_bundle_with_placements(rig, &self.instruments, &presets, &self.modules, &self.placements).map_err(|e| format!("{e:#}"))?;
        b.rig_presets = self.presets_of(&b.rig.subject);
        Ok(b)
    }
}

/// is `e` one of `toon`'s rigs: its toon names it, or – naming none – its character's own toon is it (an item's rig is
/// every toon's); no toon open: every rig
pub fn of_toon(e: &Entry, toon: Option<&str>, registry: &str) -> bool {
    let Some(t) = toon else { return true };
    if e.toons.iter().any(|x| x == t) {
        return true;
    }
    e.toons.iter().all(|x| x == "*") && toon::character(&e.subject).is_none_or(|c| toon::own_toon(registry, c).as_deref() == Some(t))
}

/// how the offline copy stands to the server: "older" / "newer"; None: made on the server's version
pub fn compare(made_on: Option<u64>, server: Option<u64>) -> Option<&'static str> {
    match (made_on, server) {
        (a, b) if a == b => None,
        (Some(a), Some(b)) => Some(if a < b { "older" } else { "newer" }),
        (None, _) => Some("older"),
        (Some(_), None) => Some("newer"),
    }
}

fn version(v: Option<u64>) -> String {
    v.map_or_else(|| "no version".into(), |v| format!("v{v}"))
}

/// the offline copy of a rig, when it differs from the server's
#[derive(Debug, Clone, PartialEq)]
pub struct Local {
    pub subject: String,
    pub made_on: Option<u64>,
    pub server: Option<u64>,
}

impl Local {
    pub fn words(&self) -> String {
        let how = compare(self.made_on, self.server).unwrap_or("the same as");
        let than = if how == "the same as" { "" } else { " than" };
        format!("the local copy of {} (made on {}) is {how}{than} the server's {}", self.subject, version(self.made_on), version(self.server))
    }
}

/// what the rig picker may open
#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Server(String),
    Local,
}

/// a draft saved as `version`, and where it is published
#[cfg(test)]
pub fn saved_words(version: u64, link: &str) -> String {
    format!("saved as draft v{version} – publish it in the creator: {link}")
}

/// the creator's page of `key`: `DECK_CREATOR`, else the API's host as the creator's (`api.` → `creator.`, the dev
/// API's port → the dev creator's, shared/dev-ports.json)
pub fn creator_link(api: &str, key: &str) -> String {
    let base = std::env::var("DECK_CREATOR").ok().filter(|c| !c.trim().is_empty()).unwrap_or_else(|| {
        let root = api.trim_end_matches('/').trim_end_matches("/api");
        root.replacen("//api.", "//creator.", 1).replacen(":9000", ":10000", 1)
    });
    format!("{}/edit/{key}", base.trim_end_matches('/'))
}

/// where Build's rig keeps what the server has not got: its outbox entry, the file `--draft` names, or nowhere (a check
/// run, a scene's member opened as its rig)
#[derive(Debug, Clone, PartialEq)]
pub enum Copy {
    Outbox,
    File(PathBuf),
    Nothing,
}

const KIND: &str = "rig";

/// the draft files of before the outbox (`<cache>/drafts/<subject>.rig.toml`), each read once into it and removed
pub fn migrate(cache: &Path, outbox: &Outbox) {
    let Ok(files) = std::fs::read_dir(cache.join("drafts")) else { return };
    for f in files.flatten().map(|f| f.path()) {
        let Some(subject) = f.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".rig.toml")) else { continue };
        let Some((version, body)) = std::fs::read_to_string(&f).ok().and_then(|t| wires::draft_text(&t)) else { continue };
        if outbox.get(KIND, subject).is_none() {
            outbox.put(&autosave::Entry::new(KIND, subject, version, body));
        }
        if outbox.get(KIND, subject).is_some() {
            let _ = std::fs::remove_file(&f);
        }
    }
}

/// what plays at the start: the outbox's copy of `subject` over `base`, and the version it was made on
pub fn kept(outbox: &Outbox, subject: &str, base: &Bundle) -> (Bundle, Option<Option<u64>>) {
    match outbox.get(KIND, subject) {
        Some(e) => (wires::over(&e.body, base), Some(e.base)),
        None => (base.clone(), None),
    }
}

/// `server` with the presets the outbox's copy of `subject` was turned on in place of its own: saving a turned one over a
/// newer one of the server's is then refused
pub fn made_from(outbox: &Outbox, subject: &str, server: Bundle) -> Bundle {
    match outbox.get(KIND, subject) {
        Some(e) => wires::made_from(&e.body, server),
        None => server,
    }
}

fn base_path(cache: &Path, subject: &str) -> PathBuf {
    cache.join("drafts").join(format!("{subject}.base.json"))
}

/// what the offline copy is the difference to: the server's bundle as last opened, else the deck's core rig
pub fn base(cache: &Path, subject: &str) -> anyhow::Result<(Bundle, Option<u64>)> {
    let kept = std::fs::read_to_string(base_path(cache, subject)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
    if let Some(b) = kept.as_ref().and_then(|k| serde_json::from_value::<Bundle>(k["bundle"].clone()).ok()) {
        return Ok((b, kept.and_then(|k| k["version"].as_u64())));
    }
    match Bundle::core(subject) {
        Some(b) => Ok((b?, None)),
        None => Ok((Bundle::empty(subject), None)),
    }
}

/// the characters of `toon` in the library's registry (every one with no toon open) that have no rig in the catalog
pub fn without_rig(c: &Catalog, registry: &str, toon: Option<&str>) -> Vec<String> {
    let v: Value = serde_json::from_str(registry).unwrap_or_default();
    let list = v["characters"].as_array().or_else(|| v["content"]["characters"].as_array()).cloned().unwrap_or_default();
    let mut out: Vec<String> = list
        .iter()
        .filter(|ch| toon.is_none_or(|t| ch["own_toon"].as_str() == Some(t)))
        .filter_map(|ch| ch["id"].as_str())
        .map(|id| format!("character.{id}"))
        .filter(|s| c.rig(s).is_none())
        .collect();
    out.sort();
    out
}

/// what opens for `subject` (a `Read`'s rig parts): its draft, else the catalog's rig, else – a character without
/// one – its empty rig
fn read(catalog: &Catalog, subject: &str, draft: Option<crate::show::api::Draft>) -> Result<(String, Bundle, Option<u64>), String> {
    let (content, at) = match draft {
        Some(d) => (d.content, d.version),
        None => match catalog.rig(subject) {
            Some(e) => (e.content.clone(), e.latest),
            None if toon::character(subject).is_some() => return Ok((subject.to_string(), Bundle::empty(subject), None)),
            None => return Err(format!("rig:{subject}: not on the server")),
        },
    };
    Ok((subject.to_string(), catalog.bundle(content)?, at))
}

fn keep_base(cache: &Path, subject: &str, bundle: &Bundle, version: Option<u64>) {
    let text = serde_json::json!({ "version": version, "bundle": bundle }).to_string();
    let path = base_path(cache, subject);
    let _ = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::write(&path, text));
}

/// A rig opened from the server and its outbox copy beside it: what plays (the copy when it was made on this very
/// version: its unsaved changes are back), and the copy to offer when it was made on another
pub fn with_copy(outbox: &Outbox, subject: &str, server: &Bundle, at: Option<u64>) -> (Bundle, Option<Local>) {
    let Some(e) = outbox.get(KIND, subject) else { return (server.clone(), None) };
    let (made_on, copy) = (e.base, wires::over(&e.body, server));
    if made_on == at {
        return (copy, None);
    }
    let same = copy.rig == server.rig && copy.instruments == server.instruments && copy.presets == server.presets;
    (server.clone(), (!same).then(|| Local { subject: subject.to_string(), made_on, server: at }))
}

/// the documents of `now` that differ from `base` beside the rig (a value set, a cable inside a track), each with its
/// key and the version it is saved on
pub fn changed(base: &Bundle, now: &Bundle, versions: &BTreeMap<String, u64>) -> Vec<(String, Value, Option<u64>)> {
    let mut out = Vec::new();
    for i in now.instruments.iter().filter(|i| !base.instruments.contains(i)) {
        let key = format!("instrument:{}", i.id);
        out.push((key.clone(), serde_json::to_value(i).unwrap_or_default(), versions.get(&key).copied()));
    }
    for p in now.presets.iter().filter(|p| !base.presets.contains(p)) {
        let key = format!("preset:{}", p.id);
        out.push((key.clone(), serde_json::to_value(p).unwrap_or_default(), versions.get(&key).copied()));
    }
    out
}

/// the changed documents first, then the rig on `base`: the first refusal stops it; what the server accepted
fn save(api: &Api, key: &str, rig: &Value, base: Option<u64>, others: &[(String, Value, Option<u64>)], rig_changed: bool) -> (Result<u64, Refusal>, Vec<Accepted>) {
    let mut got = Vec::new();
    for (k, content, on) in others {
        match api.save_draft(k, content, *on, MESSAGE) {
            Ok(v) => got.push((k.clone(), v, content.clone())),
            Err(e) => return (Err(e), got),
        }
    }
    let answer = match base.filter(|_| !rig_changed) {
        Some(version) => Ok(version),
        None => api.save_draft(key, rig, base, MESSAGE).inspect(|v| got.push((key.to_string(), *v, rig.clone()))),
    };
    (answer, got)
}

enum Listing {
    Asking(Receiver<Result<Catalog, String>>),
    Ready(Catalog),
    Failed(String),
}

/// a rig read from the server: its subject, its bundle, its version – a character rig's `character:<id>` document
/// with it (the personas' and looks' 3D authoring, #1146), why it is not there when its ask failed
type Read = Result<(String, Bundle, Option<u64>, Option<Result<crate::show::api::Draft, String>>), String>;

/// the outbox kind of a `character:<id>` document
const CHARACTER_KIND: &str = "character";

/// The `character:<id>` document open beside a character rig: the personas' and looks' 3D authoring the Creator's
/// Rig tab owns (character-rig-panel.svelte), edited through deck-space `character_art` and saved like the rig.
pub struct CharacterArt {
    /// the character's id (the entity `character:<id>`)
    pub id: String,
    /// its document as edited
    pub doc: Value,
    /// when it saves itself; its version the base of the next save
    pub auto: Autosave<()>,
}

impl CharacterArt {
    /// `draft` as the server has it – over it the outbox's copy when it was made on this very version (its unsaved
    /// changes are back); a copy made on another version stays in the outbox until the next save writes over it
    fn open(outbox: &Outbox, id: &str, draft: crate::show::api::Draft) -> CharacterArt {
        match outbox.get(CHARACTER_KIND, id).filter(|e| e.base == draft.version) {
            Some(e) => CharacterArt { id: id.to_string(), doc: e.body.clone(), auto: Autosave::kept(&e) },
            None => CharacterArt { id: id.to_string(), doc: draft.content, auto: Autosave::new(draft.version) },
        }
    }
}

/// a preset on its way: what it is, and the server's answer
type Job<T> = Receiver<(T, Result<u64, Refusal>)>;

/// what happened since the last poll, for the stage and the notice
pub enum Event {
    /// a rig came: the one in front goes behind with its own state first, then `Rigs::front`
    Opened(Box<Opened>),
    /// saved: the bundle sent is the server's now
    Saved(Box<Bundle>),
    /// The own instrument preset is stored; only now may the host persist its rig reference.
    InstrumentPreset(Box<SavedPreset>),
    /// a rig preset is stored: the loaded one of its target's rig, in front or in a tab behind
    RigPreset(Box<(Target, Loaded)>),
    Say(String, bool),
}

/// Build's rig on the server: the list, the rig open and its version, the save
pub struct Rigs {
    api: String,
    cache: PathBuf,
    pub subject: String,
    /// when it saves itself; its version is the server's open, the base of the next save (None: never saved there).
    /// A save carries back what the server accepted and the bundle sent.
    pub auto: Autosave<(Vec<Accepted>, Bundle)>,
    /// a character rig's `character:<id>` document (persona and look models, body, idle, A-pose – #1146); none for
    /// other subjects, while the rig is asked, or when its ask failed
    pub character: Option<CharacterArt>,
    listing: Listing,
    /// signed in when the list was asked: asked again when that changes
    asked_signed: bool,
    told: bool,
    opening: Option<Receiver<Read>>,
    /// the offline copy offered
    pub local: Option<Local>,
    /// what the picker shows now, by its ids
    pub choices: Vec<Choice>,
    pub outbox: Outbox,
    /// the rig preset loaded or saved last on the open rig, as the server has it: the knobs differ from it = dirty
    pub preset: Option<Loaded>,
    /// presets saved without a catalog (none came): this session's
    kept: Vec<RigPreset>,
    /// accepted while the list was asked: it may be older than they are
    late: Vec<Accepted>,
    preset_job: Option<Job<(Target, RigPreset)>>,
    instrument_preset_job: Option<Job<Box<SavedPreset>>>,
    /// notices a save could not issue (the catalog is missing); poll turns them into `Event::Say` once
    pending_events: Vec<Event>,
    /// the failure last said, so it is not repeated every autosave tick; cleared when the catalog arrives
    noted: Option<String>,
    /// the PRESET lines' reading of the working state, and the count of the catalog's changes it goes by
    pub seen: crate::rig_presets::Seen,
    pub listed: u64,
    /// when the last catalog ask started: a failed one is asked again after the retry pause, never each tick
    listed_at: Option<std::time::Instant>,
}

impl Rigs {
    pub fn new(api: &str, cache: &Path, subject: &str, version: Option<u64>, signed: bool) -> Rigs {
        let mut r = Rigs { api: api.to_string(), outbox: Outbox::current(), ..Rigs::offline(cache, subject, version, "") };
        (r.told, r.listing) = (false, Listing::Failed(String::new()));
        r.list(signed);
        r
    }

    /// no asking at all (a check run): nothing saves itself
    pub fn offline(cache: &Path, subject: &str, version: Option<u64>, why: &str) -> Rigs {
        Rigs { api: String::new(), cache: cache.to_path_buf(), subject: subject.to_string(), auto: Autosave::new(version), character: None, listing: Listing::Failed(why.to_string()), asked_signed: false, told: true, opening: None, local: None, choices: Vec::new(), outbox: Outbox::none(), preset: None, kept: Vec::new(), late: Vec::new(), preset_job: None, instrument_preset_job: None, pending_events: Vec::new(), noted: None, seen: Default::default(), listed: 0, listed_at: None }
    }

    /// a rig's presets: the catalog's (factory first, then by name), else this session's
    pub fn presets(&self, subject: &str) -> Vec<RigPreset> {
        match &self.listing {
            Listing::Ready(c) => c.presets_of(subject),
            _ => rig_preset::of_rig(&self.kept, subject).into_iter().cloned().collect(),
        }
    }

    /// every rig preset the editor knows (a scene's members find theirs among them)
    pub fn all_presets(&self) -> Vec<RigPreset> {
        match &self.listing {
            Listing::Ready(c) => c.rig_presets.clone(),
            _ => self.kept.clone(),
        }
    }

    /// every preset id there is (a new one takes none of them)
    pub fn preset_ids(&self) -> Vec<String> {
        match &self.listing {
            Listing::Ready(c) => c.rig_presets.iter().map(|p| p.id.clone()).collect(),
            _ => self.kept.iter().map(|p| p.id.clone()).collect(),
        }
    }

    fn put_preset(&mut self, p: RigPreset, version: Option<u64>) {
        match &mut self.listing {
            Listing::Ready(c) => c.put_preset(p, version),
            _ => match self.kept.iter_mut().find(|q| q.id == p.id) {
                Some(q) => *q = p,
                None => self.kept.push(p),
            },
        }
    }

    /// a preset as the list shows it, with the version the catalog has of it
    pub fn loaded(&self, preset: RigPreset) -> Loaded {
        let version = self.catalog().and_then(|c| c.versions.get(&format!("rig-preset:{}", preset.id)).copied());
        Loaded { preset, version }
    }

    /// The loaded rig preset is the one `now`'s document names: after a reload, an undo or Stop it is read from the list. While
    /// the name stays, so does what it was loaded as.
    pub fn follow_loaded(&mut self, now: &Rig) {
        let named = now.loaded_preset.as_deref();
        if self.preset.as_ref().map(|l| l.preset.id.as_str()) == named {
            return;
        }
        let all = match &self.listing {
            Listing::Ready(c) => &c.rig_presets,
            _ => &self.kept,
        };
        let found = all.iter().find(|p| Some(p.id.as_str()) == named && p.rig == now.subject).cloned();
        self.preset = found.map(|p| self.loaded(p));
    }

    /// what a preset act on the open rig `now`, or on its track `track`, is for; none: no such track
    pub fn target(&self, now: &Bundle, track: Option<&str>) -> Option<Target> {
        let rig = now.rig.subject.clone();
        let Some(id) = track else {
            let on = self.preset.as_ref().filter(|l| l.preset.rig == rig);
            return Some(Target { track: None, preset: on.map(|l| l.preset.id.clone()), pin: None, version: on.and_then(|l| l.version), rig });
        };
        let t = now.rig.tracks.iter().find(|t| t.id == id)?;
        let version = t.preset.as_ref().and_then(|p| self.catalog()?.versions.get(&format!("preset:{p}")).copied());
        Some(Target { rig, track: Some(t.id.clone()), preset: t.preset.clone(), pin: t.preset_pin.clone(), version })
    }

    /// a document the server took, into the catalog; while the list is asked, into it when it comes
    pub fn accept(&mut self, a: Accepted) {
        self.listed += 1;
        match &mut self.listing {
            Listing::Ready(c) => c.accept(a),
            _ => self.late.push(a),
        }
    }

    /// the rig that came is the open one from now on
    pub fn front(&mut self, o: &Opened) {
        (self.subject, self.local, self.preset) = (o.subject.clone(), o.local.clone(), None);
        self.auto.open(o.at);
        if o.back {
            self.auto.edit(std::time::Instant::now());
        }
    }

    /// `p` saved as a draft of `rig-preset:<id>` for `target` – over its preset on the version that was loaded –, on a
    /// thread. It is the loaded one once the server has it (`Event::RigPreset`); refused, offline or not sent leaves the
    /// loaded one as it was. A check run keeps it for the session.
    pub fn save_preset(&mut self, p: RigPreset, target: Target) -> Option<String> {
        if !self.saves() {
            self.preset = Some(Loaded { preset: p.clone(), version: None });
            self.put_preset(p.clone(), None);
            return Some(format!("preset {} kept for this session – a check run saves nothing", p.name));
        }
        if self.preset_job.is_some() {
            return Some("a preset is on its way – try again in a moment".into());
        }
        let key = format!("rig-preset:{}", p.id);
        let base = if target.preset.as_ref() == Some(&p.id) { target.version } else { self.loaded(p.clone()).version };
        let (api, content) = (self.api.clone(), serde_json::to_value(&p).unwrap_or_default());
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let answer = Api::new(api).save_draft(&key, &content, base, MESSAGE);
            let _ = tx.send(((target, p), answer));
        });
        self.preset_job = Some(rx);
        None
    }

    /// `save_preset` from the open rig `now`, and whether `now` names `p` already: only in a check run, which has no server
    /// to wait for. Else it is named on the server's answer.
    pub fn send_preset(&mut self, p: RigPreset, target: Target, now: &mut Rig, undo: &mut [Bundle]) -> (Option<String>, bool) {
        let said = self.save_preset(p, target);
        (said, !self.saves() && self.name_loaded(now, undo))
    }

    /// `now` names the loaded rig preset; false: nothing to name, or it did. A save is no undo step: what is undone from
    /// here on is turned away from it.
    pub fn name_loaded(&self, now: &mut Rig, undo: &mut [Bundle]) -> bool {
        let id = self.preset.as_ref().filter(|l| l.preset.rig == now.subject).map(|l| l.preset.id.clone());
        if id.is_none() || now.loaded_preset == id {
            return false;
        }
        undo.iter_mut().for_each(|b| b.rig.loaded_preset.clone_from(&id));
        now.loaded_preset = id;
        true
    }

    /// the catalog and the track an instrument preset is saved from, when a save may go now
    fn preset_source<'a>(&'a self, now: &'a Bundle, target: &Target) -> Result<(&'a Catalog, &'a Track), String> {
        if self.instrument_preset_job.is_some() || self.auto.busy() {
            return Err("a save is on its way – try again in a moment".into());
        }
        let id = target.track.as_deref().ok_or("no track is selected")?;
        if !self.target(now, Some(id)).is_some_and(|t| target.unchanged(&t)) {
            return Err("the track or its preset changed since – nothing was saved".into());
        }
        let catalog = self.catalog().ok_or("the immutable preset source has not loaded")?;
        let track = now.rig.tracks.iter().find(|t| t.id == id).ok_or("the selected track is gone")?;
        Ok((catalog, track))
    }

    /// The track's working state as a new preset of your own: a factory preset's child, a pinned one's exact copy standing
    /// alone, or – without a preset – its instrument's own values as a root. Catalog bytes, never the edited working
    /// document, supply the immutable parent and its rights. The track keeps its pin until the server has the new one.
    pub fn save_instrument_preset(&mut self, now: &Bundle, target: &Target, name: &str) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("a preset has a name".into());
        }
        let (catalog, track) = self.preset_source(now, target)?;
        if catalog.factory.contains_key(&format!("rig:{}", now.rig.subject)) {
            return Err("the rig is factory content – edit a copy before saving its preset reference".into());
        }
        if !self.saves() {
            return Err("sign in before saving an own instrument preset".into());
        }
        let source = self.book();
        let taken: Vec<&str> = source.presets.keys().map(String::as_str).chain(now.presets.iter().map(|p| p.id.as_str())).chain(track.preset.as_deref()).collect();
        let id = rig_preset::new_id(&track.instrument, name, &taken);
        let snapshot = now.track_snapshot(&track.id).map_err(|e| e.to_string())?;
        let made = match track.preset.as_deref() {
            None => {
                let held = if catalog.factory.contains_key(&format!("instrument:{}", track.instrument)) { Hold::Core } else { Hold::Owned };
                let saved = catalog.instrument(&track.instrument).ok_or("the track's instrument is not in the catalog")?;
                now.own_preset(&track.id, &id, held, &saved)
            }
            Some(_) if track.preset_pin.is_some() => now.pinned_copy(&track.id, &id),
            Some(parent) if catalog.factory.contains_key(&format!("preset:{parent}")) => {
                let original = source.get(parent).map_err(|e| e.to_string())?;
                if original.instrument != track.instrument || !catalog.versions.contains_key(&format!("preset:{parent}")) {
                    return Err("the selected preset has no matching immutable catalog source".into());
                }
                source.derive(parent, &id, Hold::Core, &snapshot.values)
            }
            Some(own) => return Err(format!("{own} is no factory preset: Save writes over your own")),
        };
        let mut preset = made.map_err(|e| e.to_string())?;
        preset.name.insert("en".into(), name.trim().into());
        self.send_instrument_preset(now, SavedPreset { target: target.clone(), snapshot, preset }, None)
    }

    /// The track's working state over its own preset: the same id, name, parent and rights, on the version it was made from.
    /// `base` has the preset as the working copy was made from it; one saved elsewhere since is not written over.
    pub fn overwrite_instrument_preset(&mut self, base: &Bundle, now: &Bundle, target: &Target) -> Result<(), String> {
        let (catalog, track) = self.preset_source(now, target)?;
        let id = track.preset.as_deref().filter(|_| track.preset_pin.is_none()).ok_or("the track plays no preset that can be written over")?;
        let key = format!("preset:{id}");
        if catalog.factory.contains_key(&key) {
            return Err(format!("{id} is a factory preset: it is never changed"));
        }
        if !self.saves() {
            return Err("sign in before saving an own instrument preset".into());
        }
        let source = self.book();
        let (stored, version) = source.presets.get(id).zip(catalog.versions.get(&key).copied()).ok_or_else(|| format!("{id} is not in the catalog any more"))?;
        if target.version != Some(version) || base.presets.iter().any(|p| p.id == id && p != stored) {
            return Err(format!("{id} was saved elsewhere since – your turns stay here; pick it again to take the saved one"));
        }
        let working = now.presets.iter().find(|p| p.id == id).ok_or("the track's preset is not in the rig")?;
        let snapshot = now.track_snapshot(&track.id).map_err(|e| e.to_string())?;
        let preset = source.overwritten(working, &snapshot).map_err(|e| e.to_string())?;
        self.send_instrument_preset(now, SavedPreset { target: target.clone(), snapshot, preset }, Some(version))
    }

    /// on a thread; it must play on its track before it goes
    fn send_instrument_preset(&mut self, now: &Bundle, saved: SavedPreset, on: Option<u64>) -> Result<(), String> {
        self.adopt(now, &saved).ok_or("the track changed since – nothing was saved")??;
        let (api, content) = (self.api.clone(), serde_json::to_value(&saved.preset).map_err(|e| e.to_string())?);
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let answer = Api::new(api).save_draft(&format!("preset:{}", saved.preset.id), &content, on, MESSAGE);
            let _ = tx.send((Box::new(saved), answer));
        });
        self.instrument_preset_job = Some(rx);
        Ok(())
    }

    /// `now` with the stored preset on the track it was saved from. None: that track is not here, plays another preset or was
    /// turned since – it stays as it is, the stored one is in the list.
    pub fn adopt(&self, now: &Bundle, saved: &SavedPreset) -> Option<Result<Bundle, String>> {
        let track = saved.target.track.as_deref()?;
        let same = self.target(now, Some(track)).is_some_and(|t| saved.target.unchanged(&t)) && now.track_snapshot(track).is_ok_and(|s| s == saved.snapshot);
        same.then(|| {
            let mut book = self.book();
            for p in &now.presets {
                book.presets.entry(p.id.clone()).or_insert_with(|| p.clone());
            }
            book.presets.insert(saved.preset.id.clone(), saved.preset.clone());
            let next = now.preset_picked(track, &saved.preset.id, &book)?;
            // the own values it was made of are the preset's now
            wires::checked(if saved.target.preset.is_none() { self.own_back(next, track, true) } else { next })
        })
    }

    /// `next` with what was turned on `track`'s instrument itself taken back; `alone`: not when another track plays it
    fn own_back(&self, next: Bundle, track: &str, alone: bool) -> Bundle {
        let saved = next.rig.tracks.iter().find(|t| t.id == track).and_then(|t| self.catalog()?.instrument(&t.instrument));
        match saved {
            Some(saved) => next.own_values_back(track, &saved, alone),
            None => next,
        }
    }

    /// A check run's catalog from `dir`: `rigs.json`, `instruments.json`, `presets.json`, `modules.json`, each the API's
    /// answer to `/catalog/docs/<kind>` (a missing one = none of that kind).
    pub fn read_catalog(&mut self, dir: &Path) -> Result<(), String> {
        let read = |kind: &str| std::fs::read_to_string(dir.join(format!("{kind}.json"))).unwrap_or_else(|_| r#"{ "entries": [] }"#.to_string());
        self.listing = Listing::Ready(Catalog::parse(&read("rigs"), &read("instruments"), &read("presets"), &read("modules"))?.with_rig_presets(&read("rig-presets"))?);
        Ok(())
    }

    /// a check run's rigs ask nothing, so they save nothing
    pub fn saves(&self) -> bool {
        !self.api.is_empty()
    }

    pub fn publish_waiting(&self) -> bool {
        self.preset_job.is_some() || self.instrument_preset_job.is_some() || self.auto.busy() || matches!(self.listing, Listing::Asking(_))
    }

    pub fn is_opening(&self) -> bool {
        self.opening.is_some()
    }

    pub fn preset_publish_version(&self) -> Result<Option<crate::publish_flow::Version>, String> {
        let Some(preset) = self.preset.as_ref().map(|l| &l.preset).filter(|p| !p.factory) else { return Ok(None) };
        let key = format!("rig-preset:{}", preset.id);
        let version = self.catalog()
            .filter(|c| c.rig_presets.contains(preset))
            .and_then(|c| c.versions.get(&key).copied())
            .ok_or_else(|| format!("Save {} before publishing it.", preset.name))?;
        Ok(Some(crate::publish_flow::Version { key, version }))
    }

    pub fn mark_published(&mut self, items: &[crate::publish_flow::Version]) {
        if let Listing::Ready(c) = &mut self.listing {
            for entry in &mut c.rigs {
                if items.iter().any(|item| entry.latest == Some(item.version) && item.key == format!("rig:{}", entry.subject)) {
                    entry.draft = false;
                }
            }
        }
    }

    fn list(&mut self, signed: bool) {
        let (tx, rx) = channel();
        let api = self.api.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Catalog::fetch(&Api::new(api)));
        });
        // what was accepted before this ask is in its answer
        self.late.clear();
        (self.listing, self.asked_signed, self.listed_at) = (Listing::Asking(rx), signed, Some(std::time::Instant::now()));
    }

    /// a save can say once that it cannot go (the catalog missing, a factory source unreadable): `poll` says it
    fn say_once(&mut self, key: &str, text: String) {
        if self.noted.as_deref() != Some(key) {
            self.noted = Some(key.to_string());
            self.pending_events.push(Event::Say(text, true));
        }
    }

    /// the rig as it plays, written as its outbox entry on the version open
    pub fn keep(&self, base: &Bundle, now: &Bundle) {
        self.outbox.put(&autosave::Entry::new(KIND, &self.subject, self.auto.version, wires::difference(base, now)));
    }

    /// `sent` is the server's at the version open now: kept as the base of what opens next; the entry goes unless
    /// something changed since
    pub fn saved(&self, sent: &Bundle, now: &Bundle) {
        self.saved_of(&self.subject, self.auto.version, sent, now);
    }

    /// `saved` for the rig `subject` at its own version (a tab behind)
    pub fn saved_of(&self, subject: &str, version: Option<u64>, sent: &Bundle, now: &Bundle) {
        keep_base(&self.cache, subject, sent, version);
        if now == sent {
            self.outbox.remove(KIND, subject);
        } else {
            self.outbox.put(&autosave::Entry::new(KIND, subject, version, wires::difference(sent, now)));
        }
    }

    /// the catalog once it is here (Show's new scene picks its cast from its rigs)
    pub fn catalog(&self) -> Option<&Catalog> {
        match &self.listing {
            Listing::Ready(c) => Some(c),
            _ => None,
        }
    }

    /// the threads' answers; the list asked again when the sign-in changed
    pub fn poll(&mut self, signed: bool) -> Vec<Event> {
        let mut out = std::mem::take(&mut self.pending_events);
        if !self.api.is_empty() && signed != self.asked_signed && !matches!(self.listing, Listing::Asking(_)) {
            self.list(signed);
        }
        if let Listing::Asking(rx) = &self.listing {
            if let Ok(answer) = rx.try_recv() {
                self.listing = match answer {
                    Ok(c) => Listing::Ready(c),
                    Err(why) => Listing::Failed(why),
                };
                self.listed += 1;
                if matches!(self.listing, Listing::Ready(_)) {
                    self.noted = None;
                    for a in std::mem::take(&mut self.late) {
                        self.accept(a);
                    }
                }
            }
        }
        if let (false, Listing::Ready(c)) = (self.told, &self.listing) {
            self.told = true;
            if let Some(e) = c.rig(&self.subject).filter(|e| compare(self.auto.version, e.latest).is_some()) {
                let local = Local { subject: self.subject.clone(), made_on: self.auto.version, server: e.latest };
                out.push(Event::Say(format!("{} – the rig picker opens the server's", local.words()), false));
            }
        }
        // last: every other answer is for the rig still in front
        let mut came = Vec::new();
        if let Some(Ok(answer)) = self.opening.as_ref().map(Receiver::try_recv) {
            self.opening = None;
            match answer {
                Ok((subject, server, at, art)) => {
                    self.character = match art {
                        Some(Ok(draft)) => Some(CharacterArt::open(&self.outbox, toon::character(&subject).unwrap_or_default(), draft)),
                        Some(Err(why)) => {
                            came.push(Event::Say(why, true));
                            None
                        }
                        None => None,
                    };
                    keep_base(&self.cache, &subject, &server, at);
                    let (plays, local) = with_copy(&self.outbox, &subject, &server, at);
                    let back = local.is_none() && plays != server;
                    let mut server = if back { made_from(&self.outbox, &subject, server) } else { server };
                    if let Listing::Ready(c) = &self.listing {
                        c.rebase(&mut server, &plays);
                    }
                    let empty = at.is_none() && plays.rig.tracks.is_empty();
                    let gone = self.catalog().map(|c| c.gone(&plays.rig)).unwrap_or_default();
                    came.push(Event::Opened(Box::new(Opened { subject: subject.clone(), server, plays, at, local: local.clone(), back })));
                    let words = match (local, back) {
                        (None, false) if empty =>format!("{subject} has no rig yet – start from modules or write a new module"),
                        (Some(l), _) => format!("{} – the rig picker offers it", l.words()),
                        (None, true) => format!("{subject} {}: the local copy's unsaved changes are back", version(at)),
                        (None, false) => format!("{subject} {} from the server", version(at)),
                    };
                    came.push(Event::Say(words, false));
                    came.extend(gone.iter().map(|g| Event::Say(g.words(), false)));
                }
                Err(why) => out.push(Event::Say(why, true)),
            }
        }
        if let Some(Ok(((target, p), answer))) = self.preset_job.as_ref().map(Receiver::try_recv) {
            self.preset_job = None;
            match answer {
                Ok(v) => {
                    out.push(Event::Say(format!("preset {} saved as draft v{v}", p.name), false));
                    if self.catalog().is_none() {
                        self.put_preset(p.clone(), None);
                    }
                    self.accept((format!("rig-preset:{}", p.id), v, serde_json::to_value(&p).unwrap_or_default()));
                    out.push(Event::RigPreset(Box::new((target, Loaded { preset: p, version: Some(v) }))));
                }
                Err(e) => out.push(Event::Say(format!("preset {}: {e}", p.name), true)),
            }
        }
        if let Some(Ok((saved, answer))) = self.instrument_preset_job.as_ref().map(Receiver::try_recv) {
            self.instrument_preset_job = None;
            match answer {
                Ok(version) => {
                    self.accept((format!("preset:{}", saved.preset.id), version, serde_json::to_value(&saved.preset).unwrap_or_default()));
                    out.push(Event::InstrumentPreset(saved));
                }
                Err(e) => out.push(Event::Say(format!("instrument preset not saved: {e}; the working copy stays"), true)),
            }
        }
        if let Some(((got, sent), answer)) = self.auto.poll() {
            got.into_iter().for_each(|a| self.accept(a));
            match answer {
                Ok(_) => out.push(Event::Saved(Box::new(sent))),
                // the pill says it goes again; a refusal or a conflict is said once
                Err(Refusal::Offline(_)) => {}
                Err(e) => out.push(Event::Say(e.to_string(), true)),
            }
        }
        if let Some(c) = &mut self.character {
            if let Some(((), answer)) = c.auto.poll() {
                match answer {
                    Ok(_) | Err(Refusal::Offline(_)) => {}
                    Err(e) => out.push(Event::Say(format!("character:{} – {e}", c.id), true)),
                }
            }
        }
        out.extend(came);
        out
    }

    /// the picker's rows for `toon` (`registry`: the library's characters) and what it says inside: why there is no
    /// list (`sign_in`: the sign-in's line, "" when signed in), or that it is still asked
    pub fn items(&mut self, toon: Option<&str>, registry: &str, sign_in: &str) -> (Vec<Item>, Option<String>) {
        self.choices.clear();
        let mut items = Vec::new();
        if let Some(l) = &self.local {
            self.choices.push(Choice::Local);
            items.push(Item { id: 0, label: format!("local copy of {}", l.subject), detail: compare(l.made_on, l.server).map(|h| format!("{h} than the server's")).unwrap_or_default() });
        }
        let note = match &self.listing {
            Listing::Asking(_) => Some("asking the server for the rigs …".to_string()),
            Listing::Failed(why) if !sign_in.is_empty() => Some(format!("no rigs from the server: {sign_in}{}", if why.is_empty() { String::new() } else { format!(" ({why})") })),
            Listing::Failed(why) => Some(format!("no rigs from the server: {why}")),
            Listing::Ready(c) => {
                for e in c.rigs.iter().filter(|e| of_toon(e, toon, registry)) {
                    let open = if e.subject == self.subject { " · open" } else { "" };
                    let state = if e.latest.is_none() { "in the catalog".to_string() } else { format!("{}{}", version(e.latest), if e.draft { " · draft" } else { "" }) };
                    items.push(Item { id: self.choices.len(), label: e.subject.clone(), detail: format!("{state}{open}") });
                    self.choices.push(Choice::Server(e.subject.clone()));
                }
                for subject in without_rig(c, registry, toon) {
                    let open = if subject == self.subject { " · open" } else { "" };
                    items.push(Item { id: self.choices.len(), label: subject.clone(), detail: format!("no rig yet{open}") });
                    self.choices.push(Choice::Server(subject));
                }
                (items.is_empty()).then(|| format!("no rigs for {}", toon.unwrap_or("this toon")))
            }
        };
        (items, note)
    }

    /// open `subject` from the server, on a thread (its answer comes through `poll`)
    pub fn open(&mut self, subject: &str) -> Result<(), String> {
        let copies = base(&self.cache, subject).map(|(b, _)| kept(&self.outbox, subject, &b).0.presets).unwrap_or_default();
        let Listing::Ready(c) = &mut self.listing else { return Err("no rigs from the server yet".into()) };
        c.know(copies);
        let (catalog, api, subject) = (c.clone(), self.api.clone(), subject.to_string());
        self.character = None;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let rig = Api::new(api.clone()).draft(&format!("rig:{subject}")).and_then(|d| read(&catalog, &subject, d));
            let _ = tx.send(rig.map(|(s, b, at)| {
                // a character rig's document comes along (`character:<id>`): the inspector authors its personas' and
                // looks' models and A-pose on it (deck-space character_art, #1146)
                let art = toon::character(&s).map(|id| Api::new(api).draft(&format!("character:{id}")).and_then(|d| d.ok_or_else(|| format!("character:{id}: not on the server"))));
                (s, b, at, art)
            }));
        });
        self.opening = Some(rx);
        Ok(())
    }

    /// the catalog's instrument presets that read (none until the list came)
    pub fn book(&self) -> PresetBook {
        PresetBook::new(self.catalog().into_iter().flat_map(|c| &c.presets).filter_map(|v| serde_json::from_value(v.clone()).ok()))
    }

    /// The ids a track's PRESET line lists for `instrument`: the catalog's presets, then what only the rig holds (one the
    /// catalog lost, or all of them before the list came).
    pub fn preset_choices(&self, now: &Bundle, instrument: &str) -> Vec<String> {
        let listed = self.catalog().into_iter().flat_map(|c| &c.presets).filter(|v| v["instrument"] == instrument).filter_map(|v| v["id"].as_str());
        let held = now.presets.iter().filter(|p| p.instrument == instrument).map(|p| p.id.as_str());
        let mut out: Vec<String> = Vec::new();
        for id in listed.chain(held) {
            if !out.iter().any(|x| x == id) {
                out.push(id.to_string());
            }
        }
        out
    }

    /// `track` on the preset `id` (none: the instrument's own values), as the catalog has it; one only the rig holds is
    /// taken as it stands there. One change of the bundle, so one undo step.
    pub fn pick_preset(&self, now: &Bundle, track: &str, id: Option<&str>) -> Result<Bundle, String> {
        let next = match id {
            Some(id) => {
                let listed = self.book();
                let held = PresetBook::new(now.presets.clone());
                now.preset_picked(track, id, if listed.presets.contains_key(id) { &listed } else { &held })?
            }
            None => now.track_set(&deck_space::rig::edit::Op::SetTrack { id: track.into(), instrument: None, preset: Some(String::new()), gain: None, pan: None, mute: None })?,
        };
        wires::checked(self.own_back(next, track, id.is_some()))
    }

    /// the catalog's instruments that read (none until the list came)
    pub fn instruments(&self) -> Vec<Instrument> {
        match &self.listing {
            Listing::Ready(c) => c.instruments.iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect(),
            _ => Vec::new(),
        }
    }

    /// the catalog's module documents as listed (the library's source)
    pub fn module_docs(&self) -> &[Value] {
        match &self.listing {
            Listing::Ready(c) => &c.modules,
            _ => &[],
        }
    }

    /// the catalog's modules as tracks (the core wraps each, `assign::module_track`), and why the others are not
    pub fn modules(&self) -> (Vec<(deck_space::rig::Instrument, deck_catalog::Descriptor)>, Vec<String>) {
        let Listing::Ready(c) = &self.listing else { return (Vec::new(), Vec::new()) };
        let (mut ok, mut not) = (Vec::new(), Vec::new());
        for m in &c.modules {
            match assign::module_track(m) {
                Ok(t) => ok.push(t),
                Err(e) => not.push(format!("{e:#}")),
            }
        }
        ok.sort_by(|a, b| a.0.id.cmp(&b.0.id));
        (ok, not)
    }

    /// the catalog's rig of a holder (`character:bells`), as the core makes a bundle of it
    pub fn bundle_of(&self, place: &deck_space::rig::address::Place) -> Option<Bundle> {
        let Listing::Ready(c) = &self.listing else { return None };
        c.bundle(c.rig(&format!("{}.{}", place.kind, place.id))?.content.clone()).ok()
    }

    /// the offline copy over `server`: what plays, saved on the server's version (picking it makes it the next one)
    pub fn take_local(&mut self, server: &Bundle) -> Option<Bundle> {
        let l = self.local.take()?;
        self.auto.version = l.server;
        Some(kept(&self.outbox, &self.subject, server).0)
    }

    /// `now` saved as the rig's next draft on the version open, the documents changed against `base` before it. What was
    /// turned is not among them: a preset's values and an instrument's own go only with Save, until then the outbox has them.
    pub fn save(&mut self, base: &Bundle, now: &Bundle, at: std::time::Instant) {
        if self.auto.busy() || self.instrument_preset_job.is_some() {
            return;
        }
        let Some(catalog) = self.catalog().cloned() else {
            // Asking answers through `poll` and the next due saves. Failed is said once and asked again after the
            // retry pause: the working copy keeps its edits; it must never look saved and never wait for a sign change.
            if let Listing::Failed(why) = &self.listing {
                self.say_once(&format!("catalog:{why}"), format!("rig not saved: {why} – your changes stay local, the catalog is asked again"));
                if !self.api.is_empty() && self.listed_at.is_none_or(|t| at.saturating_duration_since(t) >= crate::autosave::RETRY) {
                    self.list(self.asked_signed);
                }
            }
            return;
        };
        let versions = catalog.versions.clone();
        // A successful autosave must acknowledge only server bytes. Factory hand edits remain a difference in
        // the outbox, even after Saved rebases the host; never claim those edits were stored on the server.
        // A factory doc whose source cannot be read falls back to the server's open copy, else leaves `sent`:
        // its local edit stays a pending difference, it is never written, and the safe docs still save.
        let mut unread = Vec::new();
        let mut sent = now.clone();
        let mut made = base.clone();
        catalog.rebase(&mut made, now);
        for instrument in &mut sent.instruments {
            if catalog.factory.contains_key(&format!("instrument:{}", instrument.id)) {
                match catalog.instrument(&instrument.id)
                    .or_else(|| base.instruments.iter().find(|i| i.id == instrument.id).cloned()) {
                    Some(source) => *instrument = source,
                    None => unread.push(format!("instrument:{}", instrument.id)),
                }
            } else if let Some(source) = base.instruments.iter().find(|i| i.id == instrument.id).cloned().or_else(|| catalog.instrument(&instrument.id)) {
                *instrument = instrument.with_values_of(&source);
            }
        }
        sent.instruments.retain(|i| !unread.contains(&format!("instrument:{}", i.id)));
        for preset in &mut sent.presets {
            if catalog.factory.contains_key(&format!("preset:{}", preset.id)) {
                match catalog.preset(&preset.id)
                    .or_else(|| base.presets.iter().find(|p| p.id == preset.id).cloned()) {
                    Some(source) => *preset = source,
                    None => unread.push(format!("preset:{}", preset.id)),
                }
            } else if let Some(source) = made.presets.iter().find(|p| p.id == preset.id).cloned().or_else(|| catalog.preset(&preset.id)) {
                *preset = source;
            }
        }
        sent.presets.retain(|p| !unread.contains(&format!("preset:{}", p.id)));
        if !unread.is_empty() {
            self.say_once(&unread.join(","), format!("{} could not be read in the catalog – those local edits stay in the working copy; the rest saves", unread.join(", ")));
        }
        let key = format!("rig:{}", now.rig.subject);
        if catalog.factory.contains_key(&key) {
            if self.auto.version.is_none() { return; }
            sent.rig = base.rig.clone();
        }
        let mut others = changed(base, &sent, &versions);
        others.retain(|(key, v, _)| !catalog.factory.contains_key(key) && !catalog.holds(key, v));
        let (api, rig_changed) = (self.api.clone(), base.rig != sent.rig);
        let rig = serde_json::to_value(&sent.rig).unwrap_or_default();
        self.auto.send(at, move |on| {
            let (answer, got) = save(&Api::new(api), &key, &rig, on, &others, rig_changed);
            ((got, sent), answer)
        });
    }

    /// `op` on the open character document (deck-space `character_art::apply`): one field, one undo step – the document
    /// before, for the caller's undo. The persona and look ids are the caller's (the inspector names them).
    pub fn edit_character(&mut self, op: &deck_space::character_art::Op, at: std::time::Instant) -> Result<Value, String> {
        let Some(c) = &mut self.character else { return Err("no character document open".into()) };
        let mut next = c.doc.clone();
        deck_space::character_art::apply(&mut next, op)?;
        let before = std::mem::replace(&mut c.doc, next);
        c.auto.edit(at);
        Ok(before)
    }

    /// ctrl+z on a character field: the document back, its edit marked so it saves itself again
    pub fn restore_character(&mut self, doc: Value, at: std::time::Instant) {
        let Some(c) = &mut self.character else { return };
        c.doc = doc;
        c.auto.edit(at);
    }

    /// the character document's burst is over (or the view is left): it saves itself as `character:<id>`'s next draft
    /// on the version it was opened at, the same channel and outbox the rig's edits take
    pub fn save_character(&mut self, leave: bool, now: std::time::Instant) {
        let Some(c) = &mut self.character else { return };
        if self.api.is_empty() || !(c.auto.due(now) || (leave && c.auto.leave())) {
            return;
        }
        let (api, key, body, outbox, id) = (self.api.clone(), format!("character:{}", c.id), c.doc.clone(), self.outbox.clone(), c.id.clone());
        c.auto.send_kept(now, &outbox, CHARACTER_KIND, &id, body, move |body, base| ((), Api::new(api).save_draft(&key, body, base, MESSAGE)));
    }

    pub fn check_spores_write(&self, base: &Bundle, next: &Bundle) -> Result<(), String> {
        let empty = BTreeMap::new();
        let versions = match &self.listing { Listing::Ready(catalog) => &catalog.versions, _ => &empty };
        let others = changed(base, next, versions);
        if (base.rig != next.rig || !others.is_empty()) && self.auto.version.is_none() {
            return Err("Open a writable rig draft before editing in Spores.".into());
        }
        if let Some((key, ..)) = others.iter().find(|(_, _, base)| base.is_none()) {
            return Err(format!("{key} has no writable catalog version."));
        }
        Ok(())
    }

    /// the rig row's line: the subject and its version (where its save stands: the toolbar's pill)
    pub fn line(&self) -> String {
        format!("{} {}", self.subject, version(self.auto.version))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGS: &str = r#"{ "entries": [
        { "id": "character.catpope", "latest": 14, "draft": true, "toons": ["*"], "content": { "subject": "character.catpope" } },
        { "id": "character.nun", "latest": 3, "draft": false, "toons": ["*"], "content": { "subject": "character.nun" } },
        { "id": "item.incense_burner", "latest": null, "draft": false, "toons": ["*"], "content": { "subject": "item.incense_burner" } },
        { "id": "character.gone", "latest": 9, "removed": true, "toons": ["*"], "content": {} }
    ] }"#;
    const DOCS: &str = r#"{ "entries": [{ "id": "drone", "latest": 7, "content": { "id": "drone" } }] }"#;
    const REGISTRY: &str = r#"{ "characters": [{ "id": "catpope", "own_toon": "catpope" }, { "id": "nun", "own_toon": "feilchen" }] }"#;

    fn offline() -> Rigs {
        Rigs::offline(&std::env::temp_dir(), "character.catpope", Some(12), "")
    }

    fn ready() -> Rigs {
        let mut r = offline();
        r.listing = Listing::Ready(Catalog::parse(RIGS, DOCS, DOCS, r#"{ "entries": [] }"#).expect("it reads"));
        r
    }

    fn factory_preset_fixture(api: &str) -> (Rigs, Bundle, Bundle, deck_space::rig::Preset) {
        let base = Bundle::core("character.catpope").unwrap().unwrap();
        let selected = base.rig.tracks.iter().find(|t| t.id == "drone").unwrap().preset.as_ref().unwrap();
        let mut source = base.presets.iter().find(|p| &p.id == selected).unwrap().clone();
        source.id = "drone.ui1-factory".into();
        source.parent = None;
        source.values.insert("drone.gain".into(), 0.15);
        let mut loaded = base.clone();
        loaded.presets.push(source.clone());
        loaded = loaded.track_set(&deck_space::rig::edit::Op::SetTrack {
            id: "drone".into(), instrument: None, preset: Some(source.id.clone()), gain: None, pan: None, mute: None,
        }).unwrap();
        let now = wires::set_value(&loaded, "drone", "drone.gain", 0.37).unwrap();
        let entries = |docs: Vec<Value>| serde_json::json!({"entries": docs}).to_string();
        let instruments = entries(base.instruments.iter().map(|i| serde_json::json!({"id": i.id, "latest": 7, "content": i})).collect());
        let presets = entries(base.presets.iter().chain(std::iter::once(&source)).map(|p| serde_json::json!({
            "id": p.id, "latest": 8, "content": p, "factory": p.id == source.id, "bundle_version": "1.0.0"
        })).collect());
        let catalog = Catalog::parse(RIGS, &instruments, &presets, r#"{"entries":[]}"#).unwrap();
        let mut rigs = offline();
        rigs.api = api.into();
        rigs.listing = Listing::Ready(catalog);
        (rigs, base, now, source)
    }

    fn drone(rigs: &Rigs, now: &Bundle) -> Target {
        rigs.target(now, Some("drone")).expect("the drone track")
    }

    /// the stored child on `now`, as the host takes it
    fn adopted(rigs: &Rigs, now: &Bundle, events: Vec<Event>) -> Option<Bundle> {
        let saved = events.into_iter().find_map(|e| match e { Event::InstrumentPreset(s) => Some(s), _ => None }).expect("the child is stored");
        rigs.adopt(now, &saved).map(|b| b.expect("it plays"))
    }

    fn wait_instrument(rigs: &mut Rigs) -> Vec<Event> {
        let mut waiting = crate::autosave::tests::waiting();
        loop {
            let events = rigs.poll(false);
            if rigs.instrument_preset_job.is_none() { return events; }
            assert!(waiting(), "instrument preset save did not answer");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[test]
    fn factory_preset_save_as_stores_typed_child_before_rig_and_cold_reload() {
        let fake = crate::autosave::tests::Fake::start(&[200, 200]);
        let (mut rigs, base, now, source) = factory_preset_fixture(&fake.base);
        assert!(!base.presets.iter().any(|p| p.id == source.id), "the picked source was absent from stage.base");
        rigs.save_instrument_preset(&now, &drone(&rigs, &now), "My drone").unwrap();
        assert!(rigs.auto.version == Some(12));
        let events = wait_instrument(&mut rigs);
        let next = adopted(&rigs, &now, events).expect("the track still plays its source");
        let child_id = next.rig.tracks.iter().find(|t| t.id == "drone").unwrap().preset.as_ref().unwrap();
        let puts = fake.puts.lock().unwrap().clone();
        assert_eq!(puts.len(), 1, "only deliberate child save, not a rig reference yet");
        assert!(puts[0].0.ends_with(&format!("/entities/preset:{child_id}")));
        assert!(puts[0].1["base"].is_null());
        let child: deck_space::rig::Preset = serde_json::from_value(puts[0].1["content"].clone()).unwrap();
        assert_eq!(child.parent.as_deref(), Some(source.id.as_str()), "typed lineage, not a rig preset/origin field");
        assert_eq!(child.name.get("en").map(String::as_str), Some("My drone"));
        assert_eq!(child.rights, source.rights);
        assert_eq!(child.values.get("drone.gain"), Some(&0.37));
        assert!(next.rig.tracks.iter().find(|t| t.id == "drone").unwrap().preset_pin.is_none(), "no inherited factory pin on a new identity");
        // Production draft decoder must retain BOTH a newly picked source and the base-absent own child.
        let restored = wires::over(&wires::difference(&base, &next), &base);
        assert_eq!(restored, next);
        rigs.save(&base, &next, std::time::Instant::now());
        let (_, answer) = crate::autosave::tests::settle(&mut rigs.auto).unwrap();
        assert!(answer.is_ok());
        let puts = fake.puts.lock().unwrap().clone();
        assert_eq!(puts.len(), 2);
        assert!(puts[1].0.ends_with("/entities/rig:character.catpope"));
        assert!(puts.iter().all(|(path, _)| !path.ends_with(&format!("/entities/preset:{}", source.id))));
        // A fresh loader parses catalog-shaped answers built from immutable sources and captured stored payloads.
        let listed = |entries: Vec<Value>| serde_json::json!({"entries": entries}).to_string();
        let cold_rigs = listed(vec![serde_json::json!({"id": now.rig.subject, "latest": rigs.auto.version, "content": puts[1].1["content"]})]);
        let cold_instruments = listed(base.instruments.iter().map(|i| serde_json::json!({"id": i.id, "latest": 7, "content": i})).collect());
        let mut cold_presets: Vec<Value> = base.presets.iter().chain(std::iter::once(&source)).map(|p| serde_json::json!({
            "id": p.id, "latest": 8, "content": p, "factory": p.id == source.id, "bundle_version": "1.0.0"
        })).collect();
        cold_presets.push(serde_json::json!({"id": child.id, "latest": rigs.catalog().unwrap().versions[&format!("preset:{}", child.id)], "content": puts[0].1["content"]}));
        let cold = Catalog::parse(&cold_rigs, &cold_instruments, &listed(cold_presets), r#"{"entries":[]}"#).unwrap();
        assert!(cold.factory.contains_key(&format!("preset:{}", source.id)));
        assert!(!cold.factory.contains_key(&format!("preset:{}", child.id)), "own identity never inherits the factory badge/receipt");
        let reloaded = cold.bundle(puts[1].1["content"].clone()).unwrap();
        let book = deck_space::rig::PresetBook::new(reloaded.presets.clone());
        assert_eq!(book.resolve(child_id).unwrap().values["drone.gain"], 0.37);
        let parent: deck_space::rig::Preset = serde_json::from_value(cold.presets.iter().find(|p| p["id"] == source.id).unwrap().clone()).unwrap();
        assert_eq!(parent, source, "factory catalog bytes never changed");
        assert!(reloaded.play(None, None).is_ok());
    }

    /// the stored preset of `events`
    fn stored(events: Vec<Event>) -> SavedPreset {
        *events.into_iter().find_map(|e| match e { Event::InstrumentPreset(s) => Some(s), _ => None }).expect("the preset is stored")
    }

    /// `now` saved by itself: what the server has then
    fn autosaved(rigs: &mut Rigs, base: &Bundle, now: &Bundle) -> Bundle {
        rigs.save(base, now, std::time::Instant::now());
        answer(rigs).into_iter().find_map(|e| match e { Event::Saved(sent) => Some(*sent), _ => None }).expect("saved")
    }

    /// T7 (and T2 since only Save sends a preset): what is turned on an own preset stays here until Save, which is one PUT on
    /// its id and version; turned back it is sent again, and a cold start reads what the editor has
    #[test]
    fn an_own_preset_is_written_over_by_save_alone() {
        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut rigs, base, on_factory, _) = factory_preset_fixture(&fake.base);
        let (dir, ob) = outbox("own-turns");
        (rigs.cache, rigs.outbox) = (dir.clone(), ob.clone());
        let id = drone(&rigs, &base).preset.unwrap();
        let now = wires::set_gain(&wires::set_value(&base, "drone", "drone.gain", 0.21).unwrap(), "drone", 0.4).unwrap();
        let mut on = autosaved(&mut rigs, &base, &now);
        let paths = || fake.puts.lock().unwrap().iter().map(|(path, _)| path.rsplit('/').next().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!(paths(), ["rig:character.catpope"], "the rig's own change goes by itself, the turn does not");
        assert_eq!((&on.rig, &on.presets), (&now.rig, &base.presets));
        rigs.saved(&on, &now);
        assert_eq!(with_copy(&ob, "character.catpope", &on, rigs.auto.version).0, now, "the turn comes back on this machine");
        assert_eq!(now.track_dirty("drone", &rigs.book()), Some(true));

        rigs.overwrite_instrument_preset(&on, &now, &drone(&rigs, &now)).unwrap();
        let saved = stored(wait_instrument(&mut rigs));
        assert!(saved.over());
        saved.rebase(&mut on);
        assert_eq!((&on, rigs.adopt(&now, &saved)), (&now, Some(Ok(now.clone()))), "nothing is left to send");
        assert_eq!(now.track_dirty("drone", &rigs.book()), Some(false));
        let back = wires::set_value(&now, "drone", "drone.gain", 0.15).unwrap();
        rigs.overwrite_instrument_preset(&on, &back, &drone(&rigs, &back)).unwrap();
        stored(wait_instrument(&mut rigs)).rebase(&mut on);
        let key = format!("preset:{id}");
        assert_eq!(paths(), ["rig:character.catpope", &key, &key], "one PUT a Save");
        let puts = fake.puts.lock().unwrap().clone();
        assert_eq!((&puts[1].1["base"], &puts[2].1["base"]), (&serde_json::json!(8), &serde_json::json!(102)), "each on the version before it");
        let was = base.presets.iter().find(|p| p.id == id).unwrap();
        let sent: Preset = serde_json::from_value(puts[2].1["content"].clone()).unwrap();
        assert_eq!((&sent.id, &sent.name, &sent.parent, &sent.rights), (&was.id, &was.name, &was.parent, &was.rights));

        let listed = |entries: Vec<Value>| serde_json::json!({ "entries": entries }).to_string();
        let instruments = listed(base.instruments.iter().map(|i| serde_json::json!({ "id": i.id, "latest": 7, "content": i })).collect());
        let presets = listed(base.presets.iter().filter(|p| p.id != id).chain([&sent]).map(|p| serde_json::json!({ "id": p.id, "latest": 8, "content": p })).collect());
        let cold = Catalog::parse(RIGS, &instruments, &presets, r#"{"entries":[]}"#).unwrap().bundle(puts[0].1["content"].clone()).unwrap();
        assert_eq!(rig_preset::values_of(&cold).unwrap(), rig_preset::values_of(&back).unwrap());
        autosaved(&mut rigs, &on, &back);
        let e = rigs.overwrite_instrument_preset(&on, &on_factory, &drone(&rigs, &on_factory)).unwrap_err();
        assert!(e.contains("factory preset"), "{e}");
        assert_eq!(fake.count(), puts.len(), "nothing more to send, and never a factory key");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// T8: a preset saved from a pinned one stands alone – it plays what the pin played after the newest parent changed its
    /// values and cables –, and the pin stays until the server has it. A factory one needs its copy right.
    #[test]
    fn a_pinned_preset_is_saved_as_a_copy_that_stands_alone() {
        use deck_space::rig::content::{Pin, Stored};
        use deck_space::scene::LinkDef;
        let fake = crate::autosave::tests::Fake::start(&[409]);
        let (mut rigs, base, _, _) = factory_preset_fixture(&fake.base);
        let newest = base.presets.iter().find(|p| p.id == "drone.base").unwrap().clone();
        let parent = Preset { values: [("drone.freq".to_string(), 60.0)].into(), unlink: vec!["mix.in2".into()], ..newest.clone() };
        let link = LinkDef { from: "fifth".into(), to: "mix.in1".into(), scale: 1.0, offset: 0.0, map: Vec::new() };
        let child = Preset { id: "drone.old".into(), parent: Some(parent.id.clone()), values: [("drone.gain".to_string(), 0.22)].into(), links: vec![link], ..newest.clone() };
        let stored_as = |p: &Preset, version: &str, parent: Option<Box<Stored>>| Stored { id: p.id.clone(), version: version.into(), data: serde_json::to_value(p).unwrap(), bundle_version: None, wasm: None, modules: Default::default(), parent };
        let pin = Pin { id: child.id.clone(), version: "0123456789abcdef".into(), bundle_version: None };
        let mut now = base.clone();
        let t = now.rig.tracks.iter_mut().find(|t| t.id == "drone").unwrap();
        (t.preset, t.preset_pin) = (Some(child.id.clone()), Some(pin.clone()));
        now.placements.presets.insert(pin.key(), stored_as(&child, &pin.version, Some(Box::new(stored_as(&parent, "fedcba9876543210", None)))));
        let pinned = now.play(None, None).unwrap();

        rigs.save_instrument_preset(&now, &drone(&rigs, &now), "Kept").unwrap();
        assert!(wait_instrument(&mut rigs).iter().all(|e| matches!(e, Event::Say(_, true))), "refused: the pin stays");
        rigs.save_instrument_preset(&now, &drone(&rigs, &now), "Kept").unwrap();
        let saved = stored(wait_instrument(&mut rigs));
        assert_eq!((saved.over(), &saved.preset.parent), (false, &None));
        let next = rigs.adopt(&now, &saved).unwrap().unwrap();
        let track = next.rig.tracks.iter().find(|t| t.id == "drone").unwrap();
        assert_eq!((track.preset.as_ref(), &track.preset_pin), (Some(&saved.preset.id), &None));

        // the newest parent is the catalog's, with other values and the cable back
        let theirs = Preset { values: [("drone.freq".to_string(), 110.0), ("fifth.gain".to_string(), 0.2)].into(), ..newest };
        rigs.accept(("preset:drone.base".into(), 9, serde_json::to_value(&theirs).unwrap()));
        let cold = rigs.catalog().unwrap().bundle(serde_json::to_value(&next.rig).unwrap()).unwrap().play(None, None).unwrap();
        assert_eq!((&cold.nodes, &cold.links), (&pinned.nodes, &pinned.links));

        let mut factory = now.clone();
        factory.rig.tracks.iter_mut().find(|t| t.id == "drone").unwrap().preset_pin.as_mut().unwrap().bundle_version = Some("1.0.0".into());
        factory.placements.presets.get_mut(&pin.key()).unwrap().bundle_version = Some("1.0.0".into());
        let e = rigs.save_instrument_preset(&factory, &drone(&rigs, &factory), "Theirs").unwrap_err();
        assert!(e.contains("may not be copied"), "{e}");
        assert_eq!(fake.count(), 2);
    }

    /// T9: a rig whose preset was deleted opens with the last known values and says so; its saves never bring the preset
    /// back. With no copy known the instrument's own values play.
    #[test]
    fn a_rig_with_a_deleted_preset_opens_and_says_so() {
        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut rigs, base, _, _) = factory_preset_fixture(&fake.base);
        // the drone's preset has a deleted parent too
        let parent = Preset { id: "drone.root".into(), values: [("drone.freq".to_string(), 60.0)].into(), ..base.presets.iter().find(|p| p.id == "drone.base").unwrap().clone() };
        let child = Preset { id: "drone.base".into(), parent: Some(parent.id.clone()), values: [("drone.gain".to_string(), 0.2)].into(), ..parent.clone() };
        let content = serde_json::to_value(&base.rig).unwrap();
        let Listing::Ready(c) = &mut rigs.listing else { unreachable!() };
        c.presets.retain(|p| p["id"] != "drone.base");
        c.versions.remove("preset:drone.base");
        c.rigs[0].content = content.clone();
        let bare = c.bundle(content.clone()).expect("it opens");
        assert_eq!(bare.track_snapshot("drone").unwrap().values, BTreeMap::new());
        assert_eq!(bare.play(None, None).unwrap().value("drone_drone.gain"), Some(0.1), "the instrument's own");
        assert_eq!(c.gone(&bare.rig).iter().map(|g| g.words()).collect::<Vec<_>>(), ["track drone: the preset drone.base was deleted – no copy of it is known, so the instrument's own values play"]);

        c.remember(|id| [&parent, &child].into_iter().find(|p| p.id == id).cloned());
        let (_, opened, _) = read(c, "character.catpope", None).expect("it opens");
        let values = opened.track_snapshot("drone").unwrap().values;
        assert_eq!((values["drone.gain"], values["drone.freq"]), (0.2, 60.0), "the last known, its parent's too");
        assert_eq!(c.gone(&opened.rig).iter().map(|g| g.words()).collect::<Vec<_>>(), [
            "track drone: the preset drone.base was deleted – its last known values play",
            "track drone: the preset drone.root was deleted – its last known values play",
        ]);

        let now = wires::set_gain(&wires::set_value(&opened, "drone", "drone.gain", 0.25).unwrap(), "drone", 0.4).unwrap();
        autosaved(&mut rigs, &opened, &now);
        let puts = fake.puts.lock().unwrap().clone();
        assert_eq!(puts.iter().map(|(path, _)| path.as_str()).collect::<Vec<_>>(), ["/api/entities/rig:character.catpope"]);
        assert!(rigs.overwrite_instrument_preset(&opened, &now, &drone(&rigs, &now)).unwrap_err().contains("not in the catalog"));
    }

    /// a deleted preset the server kept no version of: this machine's copy plays
    #[test]
    fn this_machines_copy_of_a_deleted_preset_is_known() {
        let (mut rigs, base, _, _) = factory_preset_fixture("http://127.0.0.1:9/api");
        let (dir, ob) = outbox("deleted");
        (rigs.cache, rigs.outbox) = (dir.clone(), ob);
        let now = wires::set_value(&base, "drone", "drone.gain", 0.2).unwrap();
        keep_base(&dir, "character.catpope", &base, Some(12));
        rigs.keep(&base, &now);
        let Listing::Ready(c) = &mut rigs.listing else { unreachable!() };
        c.presets.retain(|p| p["id"] != "drone.base");
        rigs.open("character.catpope").unwrap();
        let c = rigs.catalog().unwrap();
        assert_eq!(c.last.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["drone.base"], "only what the list has not got");
        assert_eq!(c.bundle(serde_json::to_value(&base.rig).unwrap()).unwrap().track_snapshot("drone").unwrap().values["drone.gain"], 0.2);
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Q5: the rig's document names the rig preset loaded into it, the core takes the field, and a cold start's PRESET line has
    /// the preset again; an undo of the load goes back to the one before
    #[test]
    fn the_loaded_rig_preset_is_named_after_a_reload() {
        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut rigs, base, _, _) = factory_preset_fixture(&fake.base);
        let soft = RigPreset::capture(&base, "soft", &[]).unwrap();
        let listed = serde_json::json!({ "entries": [{ "id": soft.id, "latest": 4, "content": soft }] }).to_string();
        let Listing::Ready(c) = &mut rigs.listing else { unreachable!() };
        *c = c.clone().with_rig_presets(&listed).unwrap();
        assert!(!serde_json::to_string(&base.rig).unwrap().contains("loaded_preset"), "a rig without one is stored as before");
        let mut now = base.clone();
        now.rig.loaded_preset = Some(soft.id.clone());
        autosaved(&mut rigs, &base, &now);
        let (path, body) = fake.puts.lock().unwrap()[0].clone();
        assert!(path.ends_with("/entities/rig:character.catpope"));
        let docs = |v: Vec<Value>| v;
        let request = deck_space::rig::validate::Request {
            kind: "rigs".into(),
            id: "character.catpope".into(),
            document: body["content"].clone(),
            instruments: docs(base.instruments.iter().map(|i| serde_json::to_value(i).unwrap()).collect()),
            presets: docs(base.presets.iter().map(|p| serde_json::to_value(p).unwrap()).collect()),
            ..Default::default()
        };
        assert_eq!(request.answer().unwrap().problems, Vec::<String>::new());

        let cold = rigs.catalog().unwrap().bundle(body["content"].clone()).unwrap();
        let mut later = ready();
        later.follow_loaded(&cold.rig);
        assert_eq!(later.preset, None, "not in the list");
        later.listing = Listing::Ready(rigs.catalog().unwrap().clone());
        later.follow_loaded(&cold.rig);
        assert_eq!(later.preset, Some(Loaded { preset: soft, version: Some(4) }));
        later.follow_loaded(&base.rig);
        assert_eq!(later.preset, None, "the load undone");
    }

    /// The rig's document and its undo steps name a saved rig preset once it is accepted; a refused, unsent or waiting save
    /// leaves both, also right after the loaded one's load was undone
    #[test]
    fn only_an_accepted_save_names_the_rig_preset() {
        let soft = RigPreset::of_values("character.catpope", "soft", Default::default(), &[]);
        let warm = RigPreset::of_values("character.catpope", "warm", Default::default(), &[]);
        let names = |id: Option<&RigPreset>| {
            let mut b = Bundle::empty("character.catpope");
            b.rig.loaded_preset = id.map(|p| p.id.clone());
            b
        };
        let start = |api: &str| {
            let mut r = ready();
            r.api = api.into();
            r.preset = Some(r.loaded(soft.clone()));
            let target = r.target(&names(None), None).unwrap();
            (r, target)
        };
        let answer = |r: &mut Rigs| {
            let mut waiting = crate::autosave::tests::waiting();
            let mut saved = None;
            while r.preset_job.is_some() {
                assert!(waiting(), "no answer");
                saved = r.poll(false).into_iter().find_map(|e| match e { Event::RigPreset(s) => Some(*s), _ => None });
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            saved
        };

        let fake = crate::autosave::tests::Fake::start(&[409, 409, 403, 403]);
        for api in [fake.base.as_str(), fake.base.as_str(), "http://127.0.0.1:9/api", "busy"] {
            for named in [Some(&soft), None] {
                let (mut r, target) = start(api);
                let (_tx, rx) = channel();
                if api == "busy" {
                    r.preset_job = Some(rx);
                }
                let (mut now, mut undo) = (names(named), vec![names(None), names(named)]);
                let before = (now.clone(), undo.clone());
                assert!(!r.send_preset(warm.clone(), target, &mut now.rig, &mut undo).1);
                assert!((&now, &undo) == (&before.0, &before.1), "{api}: not before the answer");
                if api != "busy" {
                    assert!(answer(&mut r).is_none(), "{api}: refused");
                    assert!((&now, &undo) == (&before.0, &before.1), "{api}");
                }
            }
        }

        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut r, _) = start(&fake.base);
        let (mut now, mut undo) = (names(Some(&soft)), vec![names(None), names(Some(&soft))]);
        for first in [true, false] {
            let target = r.target(&now, None).unwrap();
            assert!(!r.send_preset(warm.clone(), target, &mut now.rig, &mut undo).1);
            let (target, saved) = answer(&mut r).expect("accepted");
            target.settle(&mut r.preset, saved);
            assert_eq!(r.name_loaded(&mut now.rig, &mut undo), first, "over the same one the document stays");
            assert!(now == names(Some(&warm)) && undo == [names(Some(&warm)), names(Some(&warm))], "an undo stays on it");
        }

        let (mut r, target) = start("");
        let (mut now, mut undo) = (names(None), vec![names(None)]);
        assert!(r.send_preset(warm.clone(), target, &mut now.rig, &mut undo).1, "a check run takes it at once");
        assert!(now == names(Some(&warm)) && undo == [names(Some(&warm))]);
    }

    /// a preset saved elsewhere since the working copy was made is not written over, also after a cold start; picked again
    /// it is the saved one, and Save goes on from there
    #[test]
    fn a_preset_saved_elsewhere_is_not_written_over() {
        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut rigs, base, _, _) = factory_preset_fixture(&fake.base);
        let id = drone(&rigs, &base).preset.unwrap();
        let (dir, ob) = outbox("elsewhere");
        rigs.outbox = ob.clone();
        let now = wires::set_value(&base, "drone", "drone.gain", 0.21).unwrap();
        rigs.keep(&base, &now);
        let mut theirs = base.presets.iter().find(|p| p.id == id).unwrap().clone();
        theirs.values.insert("drone.gain".into(), 0.5);
        rigs.accept((format!("preset:{id}"), 9, serde_json::to_value(&theirs).unwrap()));
        let refused = |rigs: &mut Rigs, base: &Bundle| rigs.overwrite_instrument_preset(base, &now, &drone(rigs, &now)).unwrap_err();
        assert!(refused(&mut rigs, &base).contains("saved elsewhere"));
        let mut server = base.clone();
        *server.presets.iter_mut().find(|p| p.id == id).unwrap() = theirs.clone();
        assert_eq!(with_copy(&ob, "character.catpope", &server, Some(12)).0, now);
        let mut server = made_from(&ob, "character.catpope", server);
        assert!(refused(&mut rigs, &server).contains("saved elsewhere"), "a cold start knows it too");
        assert_eq!(autosaved(&mut rigs, &server, &now).presets, base.presets, "and so after the rig saved itself");

        let picked = rigs.pick_preset(&now, "drone", Some(&id)).unwrap();
        rigs.catalog().unwrap().rebase(&mut server, &picked);
        assert_eq!(server.presets.iter().find(|p| p.id == id), Some(&theirs));
        let turned = wires::set_value(&picked, "drone", "drone.gain", 0.6).unwrap();
        rigs.overwrite_instrument_preset(&server, &turned, &drone(&rigs, &turned)).unwrap();
        stored(wait_instrument(&mut rigs));
        assert_eq!((fake.count(), &fake.puts.lock().unwrap()[0].1["base"]), (1, &serde_json::json!(9)));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Own values: what is turned on an instrument itself stays here while its other edits go by themselves; Save as preset
    /// makes a root of them, and the instrument is the catalog's again
    #[test]
    fn own_values_stay_here_until_they_are_a_preset() {
        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut rigs, base, _, _) = factory_preset_fixture(&fake.base);
        let base = rigs.pick_preset(&base, "drone", None).unwrap();
        let named = |b: &Bundle, name: &str| {
            let mut b = b.clone();
            b.instruments.iter_mut().find(|i| i.id == "drone").unwrap().name.insert("en".into(), name.into());
            b
        };
        let turned = wires::set_value(&base, "drone", "drone.gain", 0.21).unwrap();
        assert_eq!(autosaved(&mut rigs, &base, &turned), base);
        assert_eq!(fake.count(), 0, "a turn sends nothing");
        let now = named(&turned, "Low drone");
        let on = autosaved(&mut rigs, &base, &now);
        assert_eq!(on, named(&base, "Low drone"));
        assert_eq!(serde_json::from_value::<Instrument>(fake.puts.lock().unwrap()[0].1["content"].clone()).unwrap(), on.instruments.iter().find(|i| i.id == "drone").unwrap().clone());
        // renamed elsewhere since: the kept turn goes onto the newer instrument and does not bring the old one back
        let newer = named(&on, "Theirs");
        assert_eq!(wires::over(&wires::difference(&on, &now), &newer), named(&now, "Theirs"));

        rigs.save_instrument_preset(&now, &drone(&rigs, &now), "Mine").unwrap();
        let saved = stored(wait_instrument(&mut rigs));
        assert_eq!((saved.over(), &saved.preset.parent, saved.preset.values["drone.gain"]), (false, &None, 0.21));
        let put = fake.puts.lock().unwrap()[1].clone();
        assert!(put.0.ends_with(&format!("/entities/preset:{}", saved.preset.id)) && put.1["base"].is_null(), "{put:?}");
        let further = wires::set_value(&now, "drone", "drone.gain", 0.3).unwrap();
        assert!(rigs.adopt(&further, &saved).is_none(), "turned since: the turn stays");
        let next = rigs.adopt(&now, &saved).unwrap().unwrap();
        assert_eq!(next.instruments, on.instruments, "the turn is the preset's now");
        assert_eq!(rig_preset::values_of(&next).unwrap(), rig_preset::values_of(&now).unwrap(), "and sounds as it did");
        assert_eq!(rigs.pick_preset(&now, "drone", None).unwrap(), on, "none picked again takes the turn back");
    }

    /// T5: the answer comes when another tab is in front, the track plays another preset or was turned, or the list is being
    /// asked: only the target it was for may change, and the child is in the list
    #[test]
    fn a_late_answer_touches_only_its_own_target() {
        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut rigs, base, now, source) = factory_preset_fixture(&fake.base);
        let old = rigs.catalog().unwrap().clone();
        rigs.save_instrument_preset(&now, &drone(&rigs, &now), "Late").unwrap();
        // the list is asked meanwhile, and its answer was read before the child was stored
        let (tx, rx) = channel();
        rigs.listing = Listing::Asking(rx);
        let saved = wait_instrument(&mut rigs).into_iter().find_map(|e| match e { Event::InstrumentPreset(s) => Some(s), _ => None }).expect("stored");
        assert!(rigs.catalog().is_none());
        tx.send(Ok(old)).unwrap();
        rigs.poll(false);
        let id = saved.preset.id.clone();
        assert_eq!(rigs.catalog().unwrap().versions.get(&format!("preset:{id}")), Some(&101), "the older list takes it in");
        assert!(rigs.preset_choices(&base, "drone").contains(&id));

        let mut other = now.clone();
        other.rig.subject = "character.nun".into();
        assert!(rigs.adopt(&other, &saved).is_none(), "another rig in front, with a track of the same name");
        assert!(rigs.adopt(&base, &saved).is_none(), "the track plays another preset");
        assert!(rigs.adopt(&wires::set_value(&now, "drone", "drone.gain", 0.11).unwrap(), &saved).is_none(), "turned since: the turn stays");
        let mut gone = now.clone();
        gone.rig.tracks.retain(|t| t.id != "drone");
        assert!(rigs.adopt(&gone, &saved).is_none());
        let louder = wires::set_gain(&now, "voice", 0.3).unwrap();
        let next = rigs.adopt(&louder, &saved).expect("its own track is as it was").unwrap();
        assert_eq!(next.rig.tracks.iter().map(|t| (t.gain, t.preset.as_deref())).collect::<Vec<_>>(), [(0.3, Some("cathedral_voice.base")), (1.0, Some(id.as_str()))]);
        let picked = rigs.pick_preset(&base, "drone", Some(&id)).unwrap();
        assert_eq!(picked.track_snapshot("drone").unwrap().values["drone.gain"], 0.37);
        assert!(rigs.save_instrument_preset(&base, &saved.target, "Moved").unwrap_err().contains("changed since"), "a name typed for another preset");
        assert_eq!(picked.presets.iter().find(|p| p.id == source.id), Some(&source));

        // a rig preset's answer: the rig it was saved on, unless another one was loaded there
        let soft = RigPreset::of_values("character.catpope", "soft", Default::default(), &[]);
        let warm = RigPreset::of_values("character.catpope", "warm", Default::default(), &[]);
        let of = |p: &RigPreset, version| Loaded { preset: p.clone(), version: Some(version) };
        rigs.preset = Some(of(&soft, 4));
        let target = rigs.target(&now, None).unwrap();
        assert_eq!((target.preset.as_ref(), target.version), (Some(&soft.id), Some(4)));
        assert_eq!(rigs.target(&other, None).unwrap().preset, None, "another rig's line has its own");
        let (mut same, mut moved) = (rigs.preset.clone(), Some(of(&warm, 2)));
        target.settle(&mut same, of(&soft, 9));
        target.settle(&mut moved, of(&soft, 9));
        assert_eq!((same, moved), (Some(of(&soft, 9)), Some(of(&warm, 2))));
    }

    /// T4: a picked preset is the catalog's; picked again after a turn it takes the turn back, and the bundle before the
    /// pick (the one undo step) has it
    #[test]
    fn picking_a_preset_again_takes_its_turns_back() {
        let (rigs, base, _, source) = factory_preset_fixture("");
        assert!(!base.presets.iter().any(|p| p.id == source.id));
        assert!(rigs.preset_choices(&base, "drone").contains(&source.id), "the catalog's list, not only what the rig names");
        let of = |b: &Bundle| b.presets.iter().find(|p| p.id == source.id).cloned();
        let picked = rigs.pick_preset(&base, "drone", Some(&source.id)).unwrap();
        assert_eq!(of(&picked).as_ref(), Some(&source));
        let turned = wires::set_value(&picked, "drone", "drone.gain", 0.22).unwrap();
        assert_eq!(turned.track_dirty("drone", &rigs.book()), Some(true));
        let mut undo = vec![turned.clone()];
        let again = rigs.pick_preset(&turned, "drone", Some(&source.id)).unwrap();
        assert_eq!((of(&again).as_ref(), again.track_dirty("drone", &rigs.book())), (Some(&source), Some(false)), "the catalog's bytes");
        let back = undo.pop().unwrap();
        assert_eq!((of(&back).unwrap().values["drone.gain"], undo.len()), (0.22, 0), "one undo step brings the turn back");
        let none = rigs.pick_preset(&again, "drone", None).unwrap();
        assert_eq!(none.rig.tracks.iter().find(|t| t.id == "drone").unwrap().preset, None);
        // offline the rig's own copy is all there is
        let alone = offline();
        assert!(alone.preset_choices(&turned, "drone").contains(&source.id));
        assert_eq!(of(&alone.pick_preset(&turned, "drone", Some(&source.id)).unwrap()), of(&turned));
    }

    /// T3: a conflict, no answer and a save already on its way leave the loaded preset, its version and the catalog's bytes
    /// as they were, so the working state still reads as changed
    #[test]
    fn a_save_the_server_did_not_take_leaves_the_baseline() {
        let soft = RigPreset::of_values("character.catpope", "soft", [("drone:drone.gain".to_string(), 0.1)].into(), &[]);
        let turned = RigPreset { values: [("drone:drone.gain".to_string(), 0.2)].into(), ..soft.clone() };
        let listed = serde_json::json!({ "entries": [{ "id": soft.id, "latest": 4, "content": soft }] }).to_string();
        let fake = crate::autosave::tests::Fake::start(&[409]);
        for api in [fake.base.as_str(), "http://127.0.0.1:9/api", "busy"] {
            let mut r = ready();
            r.api = api.into();
            if let Listing::Ready(c) = &mut r.listing {
                *c = c.clone().with_rig_presets(&listed).unwrap();
            }
            let loaded = r.loaded(soft.clone());
            assert_eq!(loaded.version, Some(4));
            r.preset = Some(loaded.clone());
            let target = r.target(&Bundle::empty("character.catpope"), None).unwrap();
            let (_tx, rx) = channel();
            if api == "busy" {
                r.preset_job = Some(rx);
                assert!(r.save_preset(turned.clone(), target).is_some_and(|w| w.contains("on its way")));
            } else {
                assert_eq!(r.save_preset(turned.clone(), target), None);
                assert_eq!(r.preset.as_ref(), Some(&loaded), "{api}: not the loaded one before the answer");
                let mut waiting = crate::autosave::tests::waiting();
                while r.preset_job.is_some() {
                    assert!(waiting(), "no answer");
                    let said = r.poll(false);
                    assert!(said.iter().all(|e| matches!(e, Event::Say(_, true))), "{api}: refused, never saved");
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
            }
            assert_eq!(r.preset.as_ref(), Some(&loaded), "{api}");
            assert!(loaded.preset.dirty(&turned.values), "{api}: still changed");
            let c = r.catalog().unwrap();
            assert_eq!((c.rig_presets.as_slice(), c.versions.get(&format!("rig-preset:{}", soft.id))), ([soft.clone()].as_slice(), Some(&4)), "{api}");
        }
        assert_eq!(fake.puts.lock().unwrap()[0].1["base"], 4, "on the version it was loaded at");

        let fake = crate::autosave::tests::Fake::start(&[409]);
        let (mut rigs, base, _, _) = factory_preset_fixture(&fake.base);
        let before = rigs.catalog().unwrap().clone();
        let now = wires::set_value(&base, "drone", "drone.gain", 0.21).unwrap();
        rigs.overwrite_instrument_preset(&base, &now, &drone(&rigs, &now)).unwrap();
        assert!(wait_instrument(&mut rigs).iter().all(|e| matches!(e, Event::Say(_, true))), "refused, never saved");
        let after = rigs.catalog().unwrap();
        assert_eq!((&after.presets, &after.versions), (&before.presets, &before.versions), "an instrument preset's too");
    }

    #[test]
    fn factory_preset_autosave_acknowledges_only_server_bytes_and_keeps_outbox() {
        let fake = crate::autosave::tests::Fake::start(&[200]);
        let (mut rigs, base, mut now, source) = factory_preset_fixture(&fake.base);
        let instrument_id = now.rig.tracks.iter().find(|t| t.id == "drone").unwrap().instrument.clone();
        if let Listing::Ready(c) = &mut rigs.listing { c.factory.insert(format!("instrument:{instrument_id}"), Some("1.0.0".into())); }
        now.instruments.iter_mut().find(|i| i.id == instrument_id).unwrap().name.insert("en".into(), "local working instrument".into());
        let cache = std::env::temp_dir().join(format!("ui1-factory-outbox-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        rigs.cache = cache.clone();
        rigs.outbox = Outbox::at(&cache);
        rigs.keep(&base, &now);
        rigs.save(&base, &now, std::time::Instant::now());
        let ((_, sent), answer) = crate::autosave::tests::settle(&mut rigs.auto).unwrap();
        assert!(answer.is_ok());
        assert_eq!(sent.presets.iter().find(|p| p.id == source.id), Some(&source), "only immutable factory bytes are acknowledged");
        assert_ne!(sent, now);
        rigs.saved(&sent, &now);
        let reopened = Outbox::at(&cache);
        let (reloaded, conflict) = with_copy(&reopened, &now.rig.subject, &sent, rigs.auto.version);
        assert!(conflict.is_none());
        assert_eq!(reloaded, now, "hand values survive a successful autosave and cold outbox reload");
        let puts = fake.puts.lock().unwrap();
        assert_eq!(puts.len(), 1);
        assert!(puts[0].0.ends_with("/entities/rig:character.catpope"), "no factory entity PUT");
        // Fixtures intentionally remain on D:; this worker has no cleanup authority.
    }

    #[test]
    fn factory_preset_save_failure_preserves_work_and_checks_source_rights() {
        for status in [403, 409] {
            let fake = crate::autosave::tests::Fake::start(&[status]);
            let (mut rigs, base, now, _) = factory_preset_fixture(&fake.base);
            let kept = wires::difference(&base, &now);
            rigs.save_instrument_preset(&now, &drone(&rigs, &now), "Mine").unwrap();
            let events = wait_instrument(&mut rigs);
            assert!(events.iter().any(|e| matches!(e, Event::Say(_, true))));
            assert!(!events.iter().any(|e| matches!(e, Event::InstrumentPreset(_))));
            assert_eq!(wires::over(&kept, &base), now);
            assert_eq!(fake.puts.lock().unwrap().len(), 1, "no rig reference after refusal");
        }
        let fake = crate::autosave::tests::Fake::start(&[]);
        let (mut rigs, _, now, source) = factory_preset_fixture(&fake.base);
        let mut pinned = now.clone();
        pinned.rig.tracks.iter_mut().find(|t| t.id == "drone").unwrap().preset_pin = Some(deck_space::rig::content::Pin { id: source.id.clone(), version: "0123456789abcdef".into(), bundle_version: Some("1.0.0".into()) });
        assert!(rigs.save_instrument_preset(&pinned, &drone(&rigs, &pinned), "Pinned").unwrap_err().contains("is missing"), "its exact copy is not here");
        if let Listing::Ready(c) = &mut rigs.listing {
            c.presets.iter_mut().find(|p| p["id"] == source.id).unwrap()["rights"]["core"] = serde_json::json!(["play", "tweak"]);
        }
        assert!(rigs.save_instrument_preset(&now, &drone(&rigs, &now), "No right").unwrap_err().contains("may not be derived"));
        if let Listing::Ready(c) = &mut rigs.listing { c.presets.retain(|p| p["id"] != source.id); }
        assert!(rigs.save_instrument_preset(&now, &drone(&rigs, &now), "No source").is_err());
        assert!(fake.puts.lock().unwrap().is_empty());
    }

    /// Review 6bff62cc finding 1: no catalog = no silent dead end. Asking waits, Failed is said once and asked again
    /// after the retry pause; the working copy keeps its difference and nothing is sent anywhere.
    #[test]
    fn autosave_without_a_catalog_says_it_once_and_retries() {
        let fake = crate::autosave::tests::Fake::start(&[]);
        let b = Bundle::core("character.catpope").unwrap().unwrap();
        let now = wires::set_gain(&b, "drone", 0.4).unwrap();
        let mut r = offline();
        r.api = fake.base.clone();
        let t0 = std::time::Instant::now();
        r.auto.edit(t0);
        // Asking: nothing sent, nothing said; the answer comes through poll and the next due saves.
        let (_tx, rx) = channel::<Result<Catalog, String>>();
        r.listing = Listing::Asking(rx);
        r.save(&b, &now, t0);
        assert!(fake.puts.lock().unwrap().is_empty(), "pending, never sent");
        assert!(r.poll(true).iter().all(|e| !matches!(e, Event::Saved(_))));
        // Failed: said once, asked again after the pause – never each tick.
        r.listing = Listing::Failed("catalog: HTTP 500".into());
        r.listed_at = Some(t0 - crate::autosave::RETRY - std::time::Duration::from_secs(1));
        r.save(&b, &now, t0);
        assert!(matches!(r.listing, Listing::Asking(_)), "a save retry asks the catalog again without a sign change");
        let said: Vec<String> = r.poll(true).into_iter().filter_map(|e| match e { Event::Say(s, true) => Some(s), _ => None }).collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("rig not saved") && said[0].contains("changes stay local"), "{}", said[0]);
        std::thread::sleep(std::time::Duration::from_millis(50));
        let _ = r.poll(true);
        r.listing = Listing::Failed("catalog: HTTP 500".into());
        r.listed_at = Some(std::time::Instant::now());
        r.save(&b, &now, std::time::Instant::now());
        assert!(matches!(r.listing, Listing::Failed(_)), "inside the retry pause it does not ask every tick");
        assert!(r.poll(true).is_empty(), "the same failure is not said twice");
        assert_eq!(wires::over(&wires::difference(&b, &now), &b), now, "the working copy is intact");
        assert!(fake.puts.lock().unwrap().is_empty(), "no PUT without the catalog");
    }

    /// Review 6bff62cc finding 2: one factory source that does not read no longer aborts the whole save. Its local edit
    /// stays pending in the outbox, it is never written, the safe documents still save, and it is said once.
    #[test]
    fn an_unreadable_factory_source_does_not_abort_the_save() {
        let fake = crate::autosave::tests::Fake::start(&[200, 200]);
        let (mut rigs, base, mut now, source) = factory_preset_fixture(&fake.base);
        // The factory source is marked but its catalog bytes do not parse, and it was picked after open (not in base).
        if let Listing::Ready(c) = &mut rigs.listing {
            c.presets.iter_mut().for_each(|p| {
                if p["id"] == source.id { p["content"] = serde_json::json!({"id": source.id, "broken": true}); }
            });
        }
        // plus an unrelated owned instrument change that must still save
        let own_id = {
            let i = now.instruments.iter_mut().find(|i| !rigs.catalog().unwrap().factory.contains_key(&format!("instrument:{}", i.id))).expect("an owned instrument");
            i.name.insert("en".into(), "owned working instrument".into());
            i.id.clone()
        };
        let t0 = std::time::Instant::now();
        rigs.save(&base, &now, t0);
        let ((_, sent), answer) = crate::autosave::tests::settle(&mut rigs.auto).unwrap();
        assert!(answer.is_ok(), "{answer:?}");
        assert!(sent.presets.iter().all(|p| p.id != source.id), "the unreadable factory doc is not acknowledged as server bytes");
        assert!(sent.instruments.iter().find(|i| i.id == own_id).unwrap().name.get("en").is_some_and(|n| n == "owned working instrument"));
        let puts = fake.puts.lock().unwrap().clone();
        assert!(puts.iter().all(|(path, _)| !path.ends_with(&format!("/entities/preset:{}", source.id))), "the factory key is never written: {puts:?}");
        assert!(puts.iter().any(|(path, _)| path.ends_with(&format!("/entities/instrument:{own_id}"))), "the safe doc saved: {puts:?}");
        assert!(puts.iter().any(|(path, _)| path.ends_with("/entities/rig:character.catpope")));
        let said: Vec<String> = rigs.poll(true).into_iter().filter_map(|e| match e { Event::Say(s, true) => Some(s), _ => None }).collect();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains(&format!("preset:{}", source.id)) && said[0].contains("working copy"), "{}", said[0]);
        assert_eq!(wires::over(&wires::difference(&base, &now), &base), now, "the pending factory delta is not dropped");
    }

    /// the panel model: the toon's rigs with their versions, the open one marked, a removed one gone
    #[test]
    fn the_picker_lists_the_toons_rigs() {
        let mut r = ready();
        let (items, note) = r.items(Some("catpope"), REGISTRY, "");
        let rows: Vec<(&str, &str)> = items.iter().map(|i| (i.label.as_str(), i.detail.as_str())).collect();
        assert_eq!(rows, [("character.catpope", "v14 · draft · open"), ("item.incense_burner", "in the catalog")]);
        assert_eq!(note, None);
        assert_eq!(r.choices, [Choice::Server("character.catpope".into()), Choice::Server("item.incense_burner".into())]);
        assert_eq!(r.items(None, REGISTRY, "").0.len(), 3, "no toon open: every rig");
        let (none, note) = r.items(Some("plf"), REGISTRY, "");
        assert_eq!((none.len(), note.as_deref()), (1, None), "an item's rig is every toon's");
    }

    /// the panel model: the toon's characters without a rig come after its rigs, and one opens as its empty rig
    #[test]
    fn a_character_without_a_rig_is_listed_and_opens_empty() {
        let registry = r#"{ "characters": [{ "id": "catpope", "own_toon": "catpope" }, { "id": "crow-fox", "own_toon": "catpope" }, { "id": "nun", "own_toon": "feilchen" }, { "id": "boy", "own_toon": "catpope" }] }"#;
        let mut r = ready();
        let (items, _) = r.items(Some("catpope"), registry, "");
        let rows: Vec<(&str, &str)> = items.iter().map(|i| (i.label.as_str(), i.detail.as_str())).collect();
        assert_eq!(rows, [("character.catpope", "v14 · draft · open"), ("item.incense_burner", "in the catalog"), ("character.boy", "no rig yet"), ("character.crow-fox", "no rig yet")]);
        assert_eq!(r.choices[3], Choice::Server("character.crow-fox".into()));
        let Listing::Ready(c) = &r.listing else { unreachable!() };
        let (subject, bundle, at) = read(c, "character.boy", None).expect("its empty rig");
        assert_eq!((subject.as_str(), bundle, at), ("character.boy", Bundle::empty("character.boy"), None));
        assert_eq!(read(c, "item.lamp", None).unwrap_err(), "rig:item.lamp: not on the server");
        let draft = crate::show::api::Draft { content: serde_json::json!({ "subject": "character.boy", "track": [] }), version: Some(1) };
        assert_eq!(read(c, "character.boy", Some(draft)).expect("its draft").2, Some(1), "a saved draft opens, not the empty rig");
        assert!(base(&std::env::temp_dir().join("deck-editor-no-base"), "character.boy").expect("no error").0.rig.tracks.is_empty(), "no core rig: empty");
    }

    /// the panel model: the catalog's rig presets reach the rig's bundle; a check run keeps a saved one for the session,
    /// a signed-in editor sends it as a draft on the version the catalog has
    #[test]
    fn rig_presets_come_with_the_catalog_and_save_as_drafts() {
        let listed = r#"{ "entries": [
            { "id": "character.catpope.soft", "latest": 4, "content": { "id": "character.catpope.soft", "rig": "character.catpope", "name": "soft" } },
            { "id": "character.catpope.warm", "latest": 2, "content": { "id": "character.catpope.warm", "rig": "character.catpope", "name": "warm", "factory": true } },
            { "id": "broken", "latest": 1, "content": { "id": "broken", "colour": 1 } } ] }"#;
        let c = Catalog::parse(RIGS, DOCS, DOCS, r#"{ "entries": [] }"#).unwrap().with_rig_presets(listed).unwrap();
        assert_eq!(c.presets_of("character.catpope").iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["warm", "soft"], "factory first; one that does not read is left out");
        assert_eq!(c.versions.get("rig-preset:character.catpope.soft"), Some(&4));
        assert_eq!(c.bundle(serde_json::json!({ "subject": "character.catpope", "track": [] })).unwrap().rig_presets.len(), 2, "the rig's bundle carries them");

        let mut r = offline();
        let open = r.target(&Bundle::empty("character.catpope"), None).unwrap();
        let p = RigPreset::of_values("character.catpope", "Dark", [("v:osc.freq".to_string(), 110.0)].into(), &[]);
        assert!(r.save_preset(p.clone(), open.clone()).unwrap().contains("kept for this session"));
        assert_eq!((r.presets("character.catpope"), r.preset.as_ref().map(|l| &l.preset)), (vec![p.clone()], Some(&p)));

        let fake = crate::autosave::tests::Fake::start(&[200]);
        let mut r = ready();
        r.api = fake.base.clone();
        if let Listing::Ready(c) = &mut r.listing {
            *c = c.clone().with_rig_presets(listed).unwrap();
        }
        let mut soft = r.presets("character.catpope")[1].clone();
        soft.values.insert("v:osc.freq".into(), 220.0);
        assert_eq!(r.save_preset(soft.clone(), open), None, "on its way");
        let mut waiting = crate::autosave::tests::waiting();
        let said = loop {
            let events = r.poll(false);
            if let Some(Event::Say(s, false)) = events.into_iter().next() {
                break s;
            }
            assert!(waiting(), "no answer");
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        assert!(said.strip_prefix("preset soft saved as draft v").and_then(|v| v.parse::<u64>().ok()).is_some(), "{said}");
        let puts = fake.puts.lock().unwrap();
        assert!(puts[0].0.ends_with("/entities/rig-preset:character.catpope.soft"), "{}", puts[0].0);
        assert_eq!(puts[0].1["base"], 4, "on the catalog's version");
        assert_eq!(r.presets("character.catpope")[1].values.get("v:osc.freq"), Some(&220.0), "the catalog has it now");
    }

    #[test]
    fn signed_out_or_offline_the_picker_says_why_inside() {
        let mut r = Rigs::offline(&std::env::temp_dir(), "character.catpope", None, "catalog: HTTP 401");
        let (items, note) = r.items(Some("catpope"), REGISTRY, "sign in: approve code K7Q-42M at https://scutoons.com/account/decks");
        assert!(items.is_empty());
        assert_eq!(note.as_deref(), Some("no rigs from the server: sign in: approve code K7Q-42M at https://scutoons.com/account/decks (catalog: HTTP 401)"));
        let mut r = Rigs::offline(&std::env::temp_dir(), "character.catpope", None, "http://127.0.0.1:9/api/catalog/docs/rigs: connection refused");
        assert_eq!(r.items(None, "", "").1.as_deref(), Some("no rigs from the server: http://127.0.0.1:9/api/catalog/docs/rigs: connection refused"));
        assert!(r.open("character.catpope").is_err(), "nothing to open without the list");
    }

    #[test]
    fn the_offline_copy_says_older_or_newer() {
        assert_eq!(compare(Some(12), Some(14)), Some("older"));
        assert_eq!(compare(Some(15), Some(14)), Some("newer"));
        assert_eq!(compare(None, Some(14)), Some("older"));
        assert_eq!(compare(Some(14), Some(14)), None);
        let l = Local { subject: "character.catpope".into(), made_on: Some(12), server: Some(14) };
        assert_eq!(l.words(), "the local copy of character.catpope (made on v12) is older than the server's v14");
        let mut r = ready();
        r.local = Some(Local { made_on: Some(15), ..l });
        let (items, _) = r.items(Some("catpope"), REGISTRY, "");
        assert_eq!((items[0].label.as_str(), items[0].detail.as_str()), ("local copy of character.catpope", "newer than the server's"));
        assert_eq!(r.choices[0], Choice::Local);
    }

    #[test]
    fn a_save_gives_the_creators_link() {
        let link = creator_link("https://api.scutoons.com/api", "rig:character.catpope");
        assert_eq!(saved_words(15, &link), "saved as draft v15 – publish it in the creator: https://creator.scutoons.com/edit/rig:character.catpope");
        assert_eq!(creator_link("http://127.0.0.1:9000/api", "rig:x"), "http://127.0.0.1:10000/edit/rig:x");
        assert_eq!(offline().line(), "character.catpope v12");
    }

    /// no API (nothing listens on port 9): the save is offline and says where it tried
    #[test]
    fn an_offline_save_keeps_the_local_copy() {
        let (saved, _) = save(&Api::new("http://127.0.0.1:9/api".into()), "rig:character.catpope", &serde_json::json!({}), Some(12), &[], true);
        let Err(Refusal::Offline(why)) = saved else { panic!("{saved:?}") };
        assert!(why.starts_with("http://127.0.0.1:9/api/entities/rig:character.catpope"), "{why}");
    }

    fn answer(r: &mut Rigs) -> Vec<Event> {
        let mut waiting = crate::autosave::tests::waiting();
        while waiting() {
            let seen = r.poll(false);
            if !r.auto.busy() {
                return seen;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("no answer");
    }

    /// the panel model on a fake API: a burst of edits is one PUT on the version open, its answer the next base and
    /// the bundle sent the new difference; a conflict keeps yours and names both versions; offline goes again later
    #[test]
    fn the_rig_saves_itself_once_per_burst() {
        use crate::autosave::{tests::Fake, IDLE, RETRY};
        use std::time::{Duration, Instant};
        let fake = Fake::start(&[200, 409]);
        // Autosave waits for canonical factory metadata before deciding which source keys may be written.
        let mut r = ready();
        r.api = fake.base.clone();
        let b = Bundle::core("character.catpope").expect("a core rig").expect("it reads");
        let t0 = Instant::now();
        let mut now = b.clone();
        for i in 0..4 {
            now = wires::set_gain(&now, "drone", 0.1 + i as f32 * 0.1).expect("set");
            r.auto.edit(t0 + Duration::from_millis(400 * i));
            assert!(!r.auto.due(t0 + Duration::from_millis(400 * i + 100)));
        }
        let end = t0 + Duration::from_millis(1200) + IDLE;
        assert!(r.auto.due(end));
        r.save(&b, &now, end);
        r.save(&b, &now, end);
        let seen = answer(&mut r);
        assert_eq!(fake.count(), 1, "one PUT for the burst");
        let (path, body) = fake.puts.lock().unwrap()[0].clone();
        assert_eq!((path.as_str(), &body["base"]), ("/api/entities/rig:character.catpope", &serde_json::json!(12)));
        assert!(seen.iter().any(|e| matches!(e, Event::Saved(sent) if sent.rig == now.rig)));
        assert_eq!((r.auto.version, r.auto.pill()), (Some(101), "saved · v101".to_string()));
        r.auto.edit(end);
        r.save(&b, &now, end + IDLE);
        let seen = answer(&mut r);
        assert_eq!(fake.puts.lock().unwrap()[1].1["base"], 101);
        assert!(seen.iter().any(|e| matches!(e, Event::Say(w, true) if w.contains("someone saved a newer version (v902)"))));
        assert_eq!(r.auto.pill(), "conflict – v902 on the server, yours (on v101) kept locally");
        r.auto.open(Some(101));
        r.api = "http://127.0.0.1:9/api".into();
        r.auto.edit(end);
        r.save(&b, &now, end + IDLE);
        assert!(answer(&mut r).is_empty(), "offline is not said in a notice");
        assert_eq!(r.auto.pill(), "offline – kept locally");
        assert!(!r.auto.due(end + IDLE + Duration::from_secs(1)) && r.auto.due(end + IDLE + RETRY));
    }

    #[test]
    fn a_changed_preset_is_saved_beside_the_rig_on_its_version() {
        let b = Bundle::core("character.catpope").expect("a core rig").expect("it reads");
        let next = wires::set_value(&b, "drone", "drone.gain", 0.33).expect("set");
        let id = next.presets.iter().find(|p| !b.presets.contains(p)).expect("one changed").id.clone();
        let versions = BTreeMap::from([(format!("preset:{id}"), 7)]);
        let c = changed(&b, &next, &versions);
        assert_eq!(c.iter().map(|(k, _, v)| (k.as_str(), *v)).collect::<Vec<_>>(), [(format!("preset:{id}").as_str(), Some(7))]);
        assert!(changed(&b, &b, &versions).is_empty());
    }

    /// Against a running API (`DECK_TEST_API`, the test user's token in `SCUTOONS_TOKEN`; skipped without): the list,
    /// catpope opened, a gain saved as the next draft, opened again at that version, a save on the old version refused.
    #[test]
    fn against_a_server_open_and_save() {
        let Ok(api) = std::env::var("DECK_TEST_API") else { return };
        let cache = std::env::temp_dir().join(format!("deck-editor-rigs-live-{}", std::process::id()));
        let mut r = Rigs::new(&api, &cache, "character.catpope", None, true);
        let wait = |r: &mut Rigs, done: &dyn Fn(&Rigs) -> bool| {
            let mut seen = Vec::new();
            for _ in 0..400 {
                seen.extend(r.poll(true));
                if done(r) {
                    return seen;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            panic!("no answer from {api}");
        };
        wait(&mut r, &|r| matches!(r.listing, Listing::Ready(_) | Listing::Failed(_)));
        let (items, note) = r.items(None, "", "");
        assert_eq!(note, None, "{:?}", r.items(None, "", "").1);
        assert!(items.iter().any(|i| i.label == "character.catpope"), "{items:?}");
        let opened = |r: &mut Rigs, seen: Vec<Event>| {
            let o = seen.into_iter().find_map(|e| if let Event::Opened(o) = e { Some(o) } else { None }).expect("opened");
            r.front(&o);
            (o.server, o.plays)
        };
        r.open("character.catpope").expect("listed");
        let seen = wait(&mut r, &|r| r.opening.is_none());
        let (base, plays) = opened(&mut r, seen);
        let first = r.auto.version;
        // another gain each run: an unchanged save keeps its version
        let next = wires::set_gain(&plays, "drone", 0.2 + (std::process::id() % 60) as f32 / 100.0).expect("set");
        let next = wires::set_value(&next, "drone", "drone.gain", 0.33).expect("a preset's value");
        r.save(&base, &next, std::time::Instant::now());
        let seen = wait(&mut r, &|r| !r.auto.busy());
        assert_eq!(r.auto.state, crate::autosave::State::Clean);
        assert!(seen.iter().any(|e| matches!(e, Event::Saved(_))));
        let saved = r.auto.version.expect("a version");
        assert_ne!(Some(saved), first);
        r.outbox.remove(KIND, "character.catpope");
        r.open("character.catpope").expect("listed");
        let seen = wait(&mut r, &|r| r.opening.is_none());
        let (_, again) = opened(&mut r, seen);
        assert_eq!((r.auto.version, &again.rig), (Some(saved), &next.rig), "the saved draft comes back");
        r.auto.version = first;
        r.save(&base, &next, std::time::Instant::now());
        wait(&mut r, &|r| !r.auto.busy());
        assert!(matches!(r.auto.state, crate::autosave::State::Conflict(Some(_))), "{:?}", r.auto.state);
        std::fs::remove_dir_all(&cache).ok();
    }

    /// Against a running API (as above): a character without a rig opens empty, a catalog instrument becomes its first
    /// track, Save makes `rig:<subject>` a draft that opens again; its new module's first draft is taken by the server.
    #[test]
    fn against_a_server_a_rig_for_a_character_without_one() {
        let Ok(api) = std::env::var("DECK_TEST_API") else { return };
        let character = format!("norig{}", std::process::id());
        let subject = format!("character.{character}");
        let cache = std::env::temp_dir().join(format!("deck-editor-norig-live-{}", std::process::id()));
        let mut r = Rigs::new(&api, &cache, &subject, None, true);
        let wait = |r: &mut Rigs, done: &dyn Fn(&Rigs) -> bool| {
            let mut seen = Vec::new();
            for _ in 0..400 {
                seen.extend(r.poll(true));
                if done(r) {
                    return seen;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            panic!("no answer from {api}");
        };
        wait(&mut r, &|r| matches!(r.listing, Listing::Ready(_) | Listing::Failed(_)));
        r.open(&subject).expect("listed");
        let seen = wait(&mut r, &|r| r.opening.is_none());
        assert!(seen.iter().any(|e| matches!(e, Event::Say(w, false) if w.ends_with("has no rig yet – start from modules or write a new module"))));
        let o = seen.into_iter().find_map(|e| if let Event::Opened(o) = e { Some(o) } else { None }).expect("opened");
        r.front(&o);
        let (base, plays) = (o.server, o.plays);
        assert!(plays.rig.tracks.is_empty() && r.auto.version.is_none());
        let instruments = crate::adding::instruments(&plays, r.instruments());
        let first = instruments.first().cloned().expect("the catalog has instruments");
        let (next, _) = crate::adding::apply(&plays, &crate::adding::Choice::Track(Box::new(first.clone()))).expect("a track");
        r.save(&base, &next, std::time::Instant::now());
        wait(&mut r, &|r| !r.auto.busy());
        assert_eq!(r.auto.state, crate::autosave::State::Clean);
        let saved = r.auto.version.expect("its first draft");
        r.open(&subject).expect("listed");
        let seen = wait(&mut r, &|r| r.opening.is_none());
        let o = seen.into_iter().find_map(|e| if let Event::Opened(o) = e { Some(o) } else { None }).expect("opened");
        r.front(&o);
        let (_, again) = (o.server, o.plays);
        assert_eq!((r.auto.version, again.rig.tracks.iter().map(|t| t.instrument.as_str()).collect::<Vec<_>>()), (Some(saved), vec![first.id.as_str()]));
        let (key, doc) = crate::empty::new_module(&character);
        Api::new(api.clone()).save_draft(&key, &doc, None, MESSAGE).expect("the server takes the new module's first draft");
        std::fs::remove_dir_all(&cache).ok();
    }

    fn outbox(name: &str) -> (PathBuf, Outbox) {
        let dir = std::env::temp_dir().join(format!("deck-editor-rigs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ob = Outbox::at(&dir);
        (dir, ob)
    }

    #[test]
    fn opened_beside_its_copy() {
        let b = Bundle::core("character.catpope").expect("a core rig").expect("it reads");
        let next = wires::set_gain(&b, "drone", 0.5).expect("set");
        let (dir, ob) = outbox("copy");
        assert_eq!(with_copy(&ob, "character.catpope", &b, Some(14)), (b.clone(), None), "no copy");
        let mut r = Rigs::offline(&dir, "character.catpope", Some(14), "");
        r.outbox = ob.clone();
        r.keep(&b, &next);
        assert_eq!(with_copy(&ob, "character.catpope", &b, Some(14)).0.rig, next.rig, "made on this version: its changes are back");
        let (plays, local) = with_copy(&ob, "character.catpope", &b, Some(16));
        assert_eq!((plays.rig, local.map(|l| l.made_on)), (b.rig.clone(), Some(Some(14))), "made on an older one: offered");
        r.auto.version = Some(15);
        r.saved(&next, &next);
        assert!(ob.all().is_empty(), "saved as it plays: off the outbox");
        assert_eq!(base(&dir, "character.catpope").expect("kept").1, Some(15), "what opens next is the saved one");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// a draft file of before the outbox becomes the rig's entry once, and is gone; an entry already there wins
    #[test]
    fn a_legacy_draft_file_is_moved_into_the_outbox_once() {
        let b = Bundle::core("character.catpope").expect("a core rig").expect("it reads");
        let next = wires::set_gain(&b, "drone", 0.5).expect("set");
        let (dir, ob) = outbox("legacy");
        let file = dir.join("drafts").join("character.catpope.rig.toml");
        wires::save_draft(&file, &b, &next, Some(14)).expect("written");
        migrate(&dir, &ob);
        assert!(!file.exists(), "read once and moved");
        let e = ob.get(KIND, "character.catpope").expect("its entry");
        assert_eq!((e.kind.as_str(), e.base), ("rig", Some(14)));
        let (plays, made_on) = kept(&ob, "character.catpope", &b);
        assert_eq!((plays.rig, made_on), (next.rig.clone(), Some(Some(14))), "the same rig plays");
        let other = wires::set_gain(&b, "drone", 0.9).expect("set");
        wires::save_draft(&file, &b, &other, Some(3)).expect("written");
        migrate(&dir, &ob);
        assert_eq!((file.exists(), ob.get(KIND, "character.catpope").map(|e| e.base)), (false, Some(Some(14))), "the outbox's own stays");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// a character field's edit goes through the core's op onto the `character:<id>` document, hands the document
    /// before for undo and marks it for the autosave; a refused op changes nothing
    #[test]
    fn a_character_field_edits_the_doc_once() {
        use deck_space::character_art::Op;
        let mut r = offline();
        r.character = Some(CharacterArt { id: "catpope".into(), doc: serde_json::json!({ "personas": [{ "id": "regular", "looks": [] }] }), auto: Autosave::new(Some(3)) });
        let before = r
            .edit_character(&Op::SetPersonaModel { persona: "regular".into(), model: Some("characters/catpope/c.glb".into()) }, std::time::Instant::now())
            .expect("it applies");
        let c = r.character.as_ref().unwrap();
        assert_eq!(c.doc["personas"][0]["model"], serde_json::json!("characters/catpope/c.glb"));
        assert!(before["personas"][0].get("model").is_none(), "undo restores the field gone");
        assert!(c.auto.pending(), "the autosave has it next");
        assert!(r.edit_character(&Op::SetPersonaModel { persona: "gone".into(), model: None }, std::time::Instant::now()).is_err());
        assert!(r.character.as_ref().unwrap().doc["personas"][0]["model"].is_string(), "a refused op left it");
        r.restore_character(before, std::time::Instant::now());
        assert!(r.character.as_ref().unwrap().doc["personas"][0].get("model").is_none(), "ctrl+z takes it back");
    }

    /// an outbox copy of the character document made on the version open plays its unsaved edits back
    #[test]
    fn a_character_doc_opens_with_its_kept_copy() {
        let draft = crate::show::api::Draft { content: serde_json::json!({ "personas": [] }), version: Some(7) };
        let (dir, ob) = outbox("character-open");
        let e = crate::autosave::Entry::new(CHARACTER_KIND, "catpope", Some(7), serde_json::json!({ "personas": [{ "id": "regular" }] }));
        ob.put(&e);
        let c = CharacterArt::open(&ob, "catpope", draft.clone());
        assert!(c.doc["personas"].as_array().unwrap().len() == 1 && c.auto.pending(), "the kept copy plays and is sent again");
        let c = CharacterArt::open(&Outbox::none(), "catpope", draft);
        assert!(c.doc["personas"].as_array().unwrap().is_empty() && !c.auto.pending(), "the server's, nothing to send");
        std::fs::remove_dir_all(&dir).ok();
    }
}
