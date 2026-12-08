//! The stored canvas document (TRANSFORMS §6a, #1153): what an authored spore canvas is made of –
//! its spores, threads, stubs and hand layout – and the instance/clone rules on top of it. Until
//! `generator:<id>` things carry a document of their own, a canvas's home document keeps it under a
//! `canvases` map by its `generator:<id>` address – the chapter draft for a slot's own canvas
//! (§6a.2: "a canvas woven for a slot has its home there"), the same map on the Library's document
//! for the rest. Source, runs, versions, pick and instance listener switches stay with the use.
//! At home, outside listener switches are authored settings keyed by the spore's identity.
use std::collections::{BTreeSet, HashSet};

use protocol::spore_network as sp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::builtin::{self, Base};
use deck_space::scene_based::{self, Marked, Overwrite};

pub mod edit;
pub mod review;

/// the canvas document format's version
pub const FORMAT: u32 = 1;

/// the `home` of a canvas no slot owns: the Library may change its weave (§6a.2, "by rights")
pub const LIBRARY: &str = "library";

/// the map a home document keeps its canvases in: `canvases["generator:<id>"]` = the document as text,
/// like `spore_results` keeps the uses' results
pub const CANVASES: &str = "canvases";

/// the `generator:` prefix a canvas's Library address carries (`generator:render`)
const GENERATOR: &str = "generator:";

/// A "copy of" note (§6a.4): the name and version the canvas came from – a note, not a link, so
/// nothing dangles however deep the chain of clones goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// the canvas's address it was cloned from
    pub canvas: String,
    /// its name at copy time ("copy of <name> v<version>")
    pub name: String,
    pub version: u32,
}

/// A canvas's own document: the authored weave – spores, threads, stubs – and its hand layout, its
/// name, its home and its "clone of" note. The per-slot placeholders are spore ids, not data: `source`
/// is never stored (the slot's own source is injected per use), `output`'s label is the slot's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CanvasDoc {
    /// `canvas` = FORMAT
    pub canvas: u32,
    /// the canvas's Library address, `generator:<id>` – also the map key it is stored under
    pub id: String,
    /// what the Library tile and the slot's tab show
    pub name: String,
    /// where the canvas's weave may change: `story:<chapter>/<level>` (a slot's own canvas) or
    /// `library` – every other use is an instance and shares the weave locked (§6a.1)
    pub home: String,
    /// the authored change count: every weave change at the home bumps it; a "clone of" note pins it
    pub version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clone_of: Option<Provenance>,
    /// an orphan put away on demand (TRANSFORMS §6: "orphans stay, archive or delete on demand"):
    /// it is no slot's canvas and no longer a tile; the document stays in the chapter
    #[serde(default, skip_serializing_if = "is_false")]
    pub archived: bool,
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub listeners_off: std::collections::BTreeSet<String>,
    /// the master's own prompt variables (#1177, MASTERS rule 6): the names besides the slot's context
    /// (`{action}`, `{view}`) its prompt spores may read, each use setting its value. A prompt that reads a
    /// declared name a use has no value for is "missing-value"; a name neither the context gives nor the
    /// master declares is "unknown-variable" – a typo.
    #[serde(default, skip_serializing_if = "std::collections::BTreeSet::is_empty")]
    pub variables: std::collections::BTreeSet<String>,
    pub spores: Vec<sp::Spore>,
    #[serde(default)]
    pub threads: Vec<sp::Thread>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stubs: Vec<sp::Stub>,
    /// the authoring layout: hand-placed spores, groups, notes, folds
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<sp::Canvas>,
}

/// How a slot may hold the canvas (§6a.1): at its home it may change the weave; an instance shares it
/// and holds its overwrites over it (MASTERS.md rule 7, `edit::Change`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Use {
    Home,
    Instance,
}

impl Use {
    /// an instance's weave is the master's: a parameter is its overwrite, the weave itself is not changed here
    pub fn locked(self) -> bool {
        matches!(self, Use::Instance)
    }
}

impl CanvasDoc {
    /// The use a slot gets on this canvas: `slot` is the use's owner (`story:<chapter>/<level>`).
    pub fn use_at(&self, slot: &str) -> Use {
        if self.home == slot {
            Use::Home
        } else {
            Use::Instance
        }
    }

    /// The canvas opened with no slot (a master from the Library, MASTERS qualifier 2): every wildcard
    /// spore stands for nothing, so the canvas cannot run there – pick a slot to try it on. Empty =
    /// it holds no wildcard and runs anywhere.
    pub fn unresolved_without_slot(&self) -> Vec<crate::wildcard::Unresolved> {
        crate::wildcard::unresolved(&Value::Null, None, &self.spores)
    }
}

/// The spore an overwrite is on (`["spores", <id>, …]`, `["layout", "placed", <id>]`); none for the master's
/// declared names.
pub fn spore_of(at: &[String]) -> Option<&str> {
    match at {
        [spores, id, ..] if spores == "spores" => Some(id),
        [layout, placed, id] if layout == "layout" && placed == "placed" => Some(id),
        _ => None,
    }
}

/// What an instance lays over its master (MASTERS.md rule 7), kept with the use: its overwrites, and what it adds –
/// spores and the wires that are its own (a wire to or from an added spore, either end) – as an entity added to a
/// variant lies over its base. The places of its added spores are overwrites like any other place. `without_*`: the
/// spores and wires a newer version of the master added and this use left in its review (`review::settle`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Over {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub overwrites: Vec<Overwrite>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spores: Vec<sp::Spore>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub threads: Vec<sp::Thread>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub without_spores: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub without_threads: BTreeSet<String>,
}

impl Over {
    pub fn is_empty(&self) -> bool {
        *self == Over::default()
    }

    /// whether `id` is a spore this use added
    pub fn adds_spore(&self, id: &str) -> bool {
        self.spores.iter().any(|spore| spore.id == id)
    }

    /// whether `id` is a wire this use added
    pub fn adds_thread(&self, id: &str) -> bool {
        self.threads.iter().any(|thread| thread.id == id)
    }
}

/// The spores of `master` and the ones `own` adds that it lays over: an added spore under an id the master took
/// since is kept by the use and not laid over (`Added::clash`). One the use left out is not there.
fn laid_ids<'a>(master: &'a CanvasDoc, own: &'a Over) -> HashSet<&'a str> {
    let mut ids: HashSet<&str> = master.spores.iter().map(|spore| spore.id.as_str()).collect();
    let added: Vec<&str> = own.spores.iter().map(|spore| spore.id.as_str()).filter(|id| !ids.contains(id)).collect();
    ids.extend(added);
    ids.retain(|id| !own.without_spores.contains(*id));
    ids.insert(builtin::SOURCE);
    ids
}

/// whether the spore an overwrite is on is there to read it (the slot's own `source` always is)
fn still_there(ids: &HashSet<&str>, at: &[String]) -> bool {
    spore_of(at).is_none_or(|id| ids.contains(id))
}

/// The value at `at` in a canvas document as JSON, as an overwrite reads it (`scene_based::lookup`); the declared
/// names are a set, so none of them is an empty set.
pub(crate) fn value_at(doc: &Value, at: &[String]) -> Option<Option<Value>> {
    let found = scene_based::lookup(doc, at)?;
    Some(match found {
        None if at == ["variables"] => Some(Value::Array(Vec::new())),
        found => found,
    })
}

/// The master as an instance reads it (MASTERS.md rule 7): the spores and wires it adds laid over the master's
/// weave, then each of its overwrites. An overwrite whose spore left, an added spore or wire whose id the master took
/// since, is kept by the use, marked, and not laid over.
pub fn overlaid(master: &CanvasDoc, own: &Over) -> Result<CanvasDoc, String> {
    if own.is_empty() {
        return Ok(master.clone());
    }
    let mut read = master.clone();
    read.spores.retain(|spore| !own.without_spores.contains(&spore.id));
    read.threads.retain(|thread| !own.without_threads.contains(&thread.id));
    let spores: HashSet<String> = master.spores.iter().map(|spore| spore.id.clone()).collect();
    read.spores.extend(own.spores.iter().filter(|spore| !spores.contains(&spore.id)).cloned());
    let threads: HashSet<String> = master.threads.iter().map(|thread| thread.id.clone()).collect();
    read.threads.extend(own.threads.iter().filter(|thread| !threads.contains(&thread.id)).cloned());
    let ids = laid_ids(master, own);
    let mut json = serde_json::to_value(&read).map_err(|why| why.to_string())?;
    let mut overwrites: Vec<&Overwrite> = own.overwrites.iter().filter(|overwrite| still_there(&ids, &overwrite.at)).collect();
    // a spore overwritten as a whole goes under the overwrites of its fields
    overwrites.sort_by_key(|overwrite| overwrite.at.len());
    for overwrite in overwrites {
        scene_based::put(&mut json, &overwrite.at, overwrite.value.clone());
    }
    serde_json::from_value(json).map_err(|why| format!("The canvas's overwrites leave no readable canvas: {why}"))
}

/// One overwrite an instance holds, as the canvas marks it: where, the spore it is on, and its mark – the
/// master's value is no longer the one it saw (the overwrite holds), or its spore left the master.
#[derive(Debug, Clone, PartialEq)]
pub struct Overwritten {
    pub at: Vec<String>,
    pub spore: Option<String>,
    pub mark: Option<Marked>,
}

/// The instance's overwrites over `master`, each with its mark. The places of its added spores belong to them
/// (`added`), not to this list.
pub fn overwritten(master: &CanvasDoc, own: &Over) -> Result<Vec<Overwritten>, String> {
    let json = serde_json::to_value(master).map_err(|why| why.to_string())?;
    let ids = laid_ids(master, own);
    Ok(own
        .overwrites
        .iter()
        .filter(|overwrite| spore_of(&overwrite.at).is_none_or(|id| !own.adds_spore(id) || master.spores.iter().any(|spore| spore.id == id)))
        .map(|overwrite| {
            let now = value_at(&json, &overwrite.at).filter(|_| still_there(&ids, &overwrite.at));
            let mark = match now {
                None => Some(Marked::Gone),
                Some(now) if now != overwrite.seen => Some(Marked::Changed { now }),
                Some(_) => None,
            };
            Overwritten {
                at: overwrite.at.clone(),
                spore: spore_of(&overwrite.at).map(str::to_string),
                mark,
            }
        })
        .collect())
}

/// One spore or wire an instance adds over its master. `clash`: the master took its id since, so it is kept by the
/// use and not laid over – taken out, or the master's own kept. `broken`: a wire with an end that is no spore of the
/// canvas as the use reads it (the master's spore it was wired to left).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    pub spore: Option<String>,
    pub thread: Option<String>,
    pub clash: bool,
    pub broken: bool,
}

/// What the instance adds over `master`, spores first, each with its state.
pub fn added(master: &CanvasDoc, own: &Over) -> Vec<Added> {
    let ids = laid_ids(master, own);
    let spores = own.spores.iter().map(|spore| Added {
        spore: Some(spore.id.clone()),
        thread: None,
        clash: master.spores.iter().any(|known| known.id == spore.id),
        broken: false,
    });
    let threads = own.threads.iter().map(|thread| Added {
        spore: None,
        thread: Some(thread.id.clone()),
        clash: master.threads.iter().any(|known| known.id == thread.id),
        broken: !ids.contains(thread.from.spore.as_str()) || !ids.contains(thread.to.spore.as_str()),
    });
    spores.chain(threads).collect()
}

/// Read a stored canvas by its `generator:<id>` ref out of a home document's `canvases` map.
/// `None` for another kind of ref or a canvas the document does not hold (a shipped canvas then, or
/// none); a broken or foreign document is refused, never read.
pub fn read(holder: &Value, canvas: &str) -> Result<Option<CanvasDoc>, String> {
    read_at(holder, canvas, canvas)
}

/// `read`, the document kept under `key`: a pinned master's version is kept beside the others as
/// `generator:<id>@<version>` (`results::story::pinned`).
pub(crate) fn read_at(holder: &Value, key: &str, canvas: &str) -> Result<Option<CanvasDoc>, String> {
    if !canvas.starts_with(GENERATOR) {
        return Ok(None);
    }
    let Some(text) = holder
        .get(CANVASES)
        .and_then(|map| map.get(key))
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };
    let doc: CanvasDoc =
        serde_json::from_str(text).map_err(|why| format!("The canvas document is broken: {why}"))?;
    if doc.canvas != FORMAT {
        return Err("The canvas document is a different format.".into());
    }
    if doc.id != canvas {
        return Err("The canvas document names a different canvas.".into());
    }
    let mut seen = HashSet::new();
    if doc
        .spores
        .iter()
        .any(|spore| spore.id.is_empty() || !seen.insert(spore.id.as_str()))
    {
        return Err("The canvas document reuses a spore id.".into());
    }
    Ok(Some(doc))
}

/// The canvas document back into the home document under `canvases`, key order stable across
/// equivalent edits (as `results::story::store`).
pub fn store(holder: &mut Value, doc: &CanvasDoc) -> Result<(), String> {
    store_at(holder, &doc.id, doc)
}

/// `store`, the document kept under `key` (`read_at`).
pub(crate) fn store_at(holder: &mut Value, key: &str, doc: &CanvasDoc) -> Result<(), String> {
    if doc.canvas != FORMAT || !doc.id.starts_with(GENERATOR) || doc.id.len() == GENERATOR.len() {
        return Err("The canvas document has no canvas address.".into());
    }
    let mut document = serde_json::to_value(doc).map_err(|why| why.to_string())?;
    document.sort_all_objects();
    let map = holder
        .as_object_mut()
        .ok_or("The home document is no object.")?
        .entry(CANVASES)
        .or_insert_with(|| Value::Object(Default::default()));
    map.as_object_mut()
        .ok_or("The home document's canvases is no object.")?
        .insert(key.into(), Value::String(document.to_string()));
    Ok(())
}

/// The canvas a `generator:<id>` ref names, as a document: the stored one the home document holds,
/// else the shipped canvas's authored weave as an unsaved Library-home document (so an instance and a
/// clone read it the same way). Refused when the ref names no canvas at all.
pub fn resolve(
    holder: &Value,
    canvas: &str,
    base: Option<&Base>,
    output: &str,
) -> Result<CanvasDoc, String> {
    if let Some(doc) = read(holder, canvas)? {
        return Ok(doc);
    }
    if !canvas.starts_with(GENERATOR) {
        return Err("A canvas is a generator:<id> address.".into());
    }
    if !builtin::ships(canvas) {
        return Err(format!("{canvas} is no canvas."));
    }
    let mut weave = sp::Weave {
        scope: sp::Scope::Story,
        context: canvas.into(),
        levels: Vec::new(),
        spores: Vec::new(),
        threads: Vec::new(),
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: None,
    };
    builtin::author(&mut weave, canvas, base, output);
    Ok(CanvasDoc {
        canvas: FORMAT,
        id: canvas.into(),
        name: builtin::RENDER_NAME.into(),
        home: LIBRARY.into(),
        version: 1,
        clone_of: None,
        archived: false,
        listeners_off: Default::default(),
        variables: Default::default(),
        spores: weave
            .spores
            .into_iter()
            .filter(|spore| spore.id != builtin::SOURCE)
            .collect(),
        threads: weave.threads,
        stubs: weave.stubs,
        layout: weave.canvas,
    })
}

/// Clone the authored weave without source, runs, versions or pick; outside listeners start off.
/// Its name and id are the slot's; `clone_of` records the original's name and version.
pub fn clone(
    doc: &CanvasDoc,
    name: &str,
    id: &str,
    home: &str,
) -> Result<CanvasDoc, String> {
    if name.trim().is_empty() || !id.starts_with(GENERATOR) || home.trim().is_empty() {
        return Err("A clone needs a name, a generator:<id> and a home.".into());
    }
    let old = format!("{}/", doc.id.trim_end_matches('/'));
    let mut spores = doc.spores.clone();
    // The source was never stored; the guard keeps result cards and a stray source out anyway.
    spores.retain(|spore| {
        spore.id != builtin::SOURCE
            && !spore.id.starts_with(crate::results::canvas::ITEM)
            && spore.id != crate::results::edit::PICKER
    });
    for spore in &mut spores {
        if let Some(rest) = spore.address.strip_prefix(old.as_str()) {
            spore.address = format!("{id}/{rest}");
        }
    }
    let kept: HashSet<&str> = spores.iter().map(|spore| spore.id.as_str()).collect();
    // a wire to a result card or the picker is the use's; every other comes along, a broken one as the broken wire it is
    let of_the_use = |id: &str| id.starts_with(crate::results::canvas::ITEM) || id == crate::results::edit::PICKER;
    let threads = doc
        .threads
        .iter()
        .filter(|thread| !of_the_use(&thread.from.spore) && !of_the_use(&thread.to.spore))
        .cloned()
        .collect();
    let mut layout = doc.layout.clone();
    if let Some(groups) = layout.as_mut().and_then(|doc| doc.groups.as_mut()) {
        for group in groups.iter_mut() {
            group.spores.retain(|id| kept.contains(id.as_str()));
        }
        groups.retain(|group| !group.spores.is_empty());
    }
    Ok(CanvasDoc {
        canvas: FORMAT,
        id: id.into(),
        name: name.trim().into(),
        home: home.into(),
        version: 1,
        clone_of: Some(Provenance {
            canvas: doc.id.clone(),
            name: doc.name.clone(),
            version: doc.version,
        }),
        archived: false,
        listeners_off: spores.iter().filter(|spore| crate::menu::is_outside_event(spore))
            .map(crate::menu::listener_key).collect(),
        variables: doc.variables.clone(),
        spores,
        threads,
        stubs: doc.stubs.clone(),
        layout,
    })
}

/// The canvas document's authored weave into `weave` for this slot's use: the stored spores, threads
/// and stubs, the slot's own source injected where the stored wires expect `source`, the output spore
/// relabelled to the slot's output, the hand layout laid over. A stored wire whose end has no spore
/// stays as the broken wire it is (§types) and says so.
pub fn author(weave: &mut sp::Weave, doc: &CanvasDoc, base: Option<&Base>, output: &str) {
    let mut ids: HashSet<&str> = doc.spores.iter().map(|spore| spore.id.as_str()).collect();
    let mut spores: Vec<sp::Spore> = doc
        .spores
        .iter()
        .map(|spore| {
            let mut spore = spore.clone();
            if spore.id == builtin::OUTPUT {
                spore.label = output.into();
            }
            spore
        })
        .collect();
    // the slot's own source first: where the stored wire from `source` points at, else before the rest
    if let Some(base) = base {
        if !ids.contains(builtin::SOURCE) {
            let (source, fed) = builtin::source(base);
            let at = doc
                .threads
                .iter()
                .find(|thread| thread.from.spore == builtin::SOURCE)
                .and_then(|thread| {
                    doc.spores.iter().position(|spore| spore.id == thread.to.spore)
                })
                .unwrap_or(0);
            spores.insert(at.min(spores.len()), source);
            ids.insert(builtin::SOURCE);
            if !fed {
                weave.problems.push(sp::Problem {
                    at: builtin::SOURCE.into(),
                    severity: sp::Severity::Warning,
                    text: "the built-in Render takes a scene; this base cannot feed it yet".into(),
                });
            }
        }
    } else if doc
        .threads
        .iter()
        .any(|thread| thread.from.spore == builtin::SOURCE)
    {
        weave.problems.push(sp::Problem {
            at: builtin::SOURCE.into(),
            severity: sp::Severity::Warning,
            text: "the canvas has no source: the representation is not based on another one".into(),
        });
    }
    weave.spores.extend(spores);
    for thread in &doc.threads {
        let missing = |end: &sp::End| !ids.contains(end.spore.as_str());
        if missing(&thread.from) || missing(&thread.to) {
            weave.problems.push(sp::Problem {
                at: thread.id.clone(),
                severity: sp::Severity::Warning,
                text: "the wire has an end that is no spore of this canvas".into(),
            });
        }
        // kept either way: a wire that stops matching is a broken wire, drawn as one
        weave.threads.push(thread.clone());
    }
    weave.stubs.extend(doc.stubs.iter().cloned());
    weave.canvas = doc.layout.clone();
}

/// serde's `skip_serializing_if` for a flag that is usually false
fn is_false(flag: &bool) -> bool {
    !*flag
}

/// a `generator:` id slug of a name ("Cat Pope walk v3" → `cat-pope-walk-v3`)
pub fn slug(name: &str) -> String {
    let mut slug = String::new();
    let mut dash = false;
    for c in name.trim().chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            dash = false;
        } else if !slug.is_empty() && !dash {
            slug.push('-');
            dash = true;
        }
    }
    slug.trim_end_matches('-').into()
}

/// A canvas id the home document does not use yet: `generator:<slug>`, numbered `-2`, `-3` … when
/// taken (§6a.3). The shipped canvases' ids are taken too.
pub fn free_id(holder: &Value, name: &str) -> String {
    let base = slug(name);
    let base = if base.is_empty() { "canvas" } else { &base };
    let mut n = 1;
    loop {
        let id = if n == 1 {
            format!("{GENERATOR}{base}")
        } else {
            format!("{GENERATOR}{base}-{n}")
        };
        // a pinned master's address is taken as well
        let taken = id == builtin::RENDER
            || holder
                .get(CANVASES)
                .and_then(Value::as_object)
                .is_some_and(|map| map.keys().any(|key| key.split('@').next() == Some(id.as_str())));
        if !taken {
            return id;
        }
        n += 1;
    }
}

/// A canvas name the home document does not use yet: `<name>`, numbered ` 2`, ` 3` … when taken.
pub fn free_name(holder: &Value, name: &str) -> String {
    let name = name.trim();
    let names: HashSet<String> = holder
        .get(CANVASES)
        .and_then(Value::as_object)
        .map(|map| {
            map.values()
                .filter_map(Value::as_str)
                .filter_map(|text| {
                    serde_json::from_str::<CanvasDoc>(text)
                        .ok()
                        .map(|doc| doc.name)
                })
                .collect()
        })
        .unwrap_or_default();
    let mut n = 1;
    loop {
        let free = if n == 1 {
            name.to_string()
        } else {
            format!("{name} {n}")
        };
        if free != builtin::RENDER_NAME && !names.contains(&free) {
            return free;
        }
        n += 1;
    }
}
