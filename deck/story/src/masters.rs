//! Master canvases and their bundles (MASTERS.md rules 3, 4 and 8, decision 5): a master is a spore canvas kept for
//! reuse, addressed `generator:<id>` like every canvas; a slot's canvas is an instance pinned to the master's version
//! it took (`Pin`, the placements' pin). A bundle is a named set of masters, defined once for the universe, that says
//! which master a new slot of each kind starts with. The universe, a toon and a chapter each name the bundles they use
//! (`Uses`); a lower level inherits its parent's, adds one or leaves one out, and a new slot starts with the nearest
//! level's master for its kind. A shipped (factory) bundle is read only. The rules live here once; editors and the
//! server ask them.
use crate::pin::Pin;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// the kind word of a canvas's Library address and of a master's pin selector (`generator:<id>@<version>`)
pub const KIND: &str = "generator";

/// A named set of masters, defined once for the universe.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    /// `[a-z0-9][a-z0-9_.-]{0,63}`, made from its first name
    pub id: String,
    /// what the Library's group head shows ("Cat Pope noir")
    pub name: String,
    /// shipped with the platform: read only, changed through a copy
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub factory: bool,
    /// its masters' addresses (`generator:<id>`) in the Library's order; a master is in one bundle
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masters: Vec<String>,
    /// a slot's kind (the word its canvas's output yields: `still`, `video`, `scene`) → the master a new slot of that
    /// kind starts with, one of `masters`
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub starts: BTreeMap<String, String>,
    /// the Library scene (`scene:<id>`) a new scene starts as a copy of, when this is the nearest bundle in use that names
    /// one (default scene paper section 5, #1223)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starter: Option<String>,
}

/// The bundles a level names: those it adds to what its parent uses, and those of its parent it leaves out. The
/// universe has no parent, so it only adds.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Uses {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub add: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub leave: Vec<String>,
}

/// How an instance's pin stands to its master.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pinned {
    /// pinned to the master's newest version
    Newest,
    /// the master has moved on: the instance stays on its version until a deliberate update
    Older { newest: Pin },
    /// the master is gone or is another canvas now: the instance keeps what it has
    Gone,
}

/// The instance's pin against the master's newest version (rule 3: an instance stays on the version it took).
pub fn pinned(pin: &Pin, newest: Option<&Pin>) -> Pinned {
    match newest {
        Some(newest) if newest.id != pin.id => Pinned::Gone,
        Some(newest) if newest.version == pin.version => Pinned::Newest,
        Some(newest) => Pinned::Older { newest: newest.clone() },
        None => Pinned::Gone,
    }
}

/// the pin an instance takes of a master at `version`: its id is the master's address without `generator:`
pub fn pin(master: &str, version: &str, bundle_version: Option<&str>) -> Result<Pin, String> {
    let id = master_id(master).ok_or_else(|| format!("'{master}' is no master (generator:<id>)"))?;
    let pin = Pin { id: id.into(), version: version.into(), bundle_version: bundle_version.map(str::to_owned) };
    if !pin.exact() {
        return Err(format!("'{version}' is no master version (16 hex)"));
    }
    Ok(pin)
}

/// the id of a master's address (`generator:shot-picture` → `shot-picture`)
pub fn master_id(address: &str) -> Option<&str> {
    address.strip_prefix(KIND)?.strip_prefix(':').filter(|id| valid_id(id))
}

/// a bundle's or a master's id: a lowercase letter or digit, then lowercase letters, digits, `_ . -`, at most 64
pub fn valid_id(id: &str) -> bool {
    let mut c = id.chars();
    matches!(c.next(), Some(f) if f.is_ascii_lowercase() || f.is_ascii_digit())
        && id.len() <= 64
        && c.all(|x| x.is_ascii_lowercase() || x.is_ascii_digit() || matches!(x, '_' | '.' | '-'))
}

/// a slot's kind word: lowercase letters
fn valid_kind(kind: &str) -> bool {
    !kind.is_empty() && kind.bytes().all(|c| c.is_ascii_lowercase())
}

impl Bundle {
    /// Everything that keeps it from being a bundle (empty = valid).
    pub fn problems(&self) -> Vec<String> {
        let mut p = Vec::new();
        if !valid_id(&self.id) {
            p.push(format!("'{}' is no bundle id (a-z, 0-9, _ . -, at most 64)", self.id));
        }
        if self.name.trim().is_empty() {
            p.push("a bundle has a name".into());
        }
        let mut seen = HashSet::new();
        for master in &self.masters {
            if master_id(master).is_none() {
                p.push(format!("'{master}' is no master (generator:<id>)"));
            } else if !seen.insert(master.as_str()) {
                p.push(format!("{master} is twice in the bundle"));
            }
        }
        if let Some(starter) = &self.starter {
            if starter.strip_prefix("scene:").is_none_or(|id| !valid_id(id)) {
                p.push(format!("'{starter}' is no scene (scene:<id>) for new scenes to start from"));
            }
        }
        for (kind, master) in &self.starts {
            if !valid_kind(kind) {
                p.push(format!("'{kind}' is no kind of slot"));
            }
            if !seen.contains(master.as_str()) {
                p.push(format!("new {kind} slots start with {master}, which is no master of this bundle"));
            }
        }
        p
    }

    /// A change to the bundle's name, masters or starts: refused on a shipped one.
    pub fn may_change(&self) -> Result<(), String> {
        if self.factory {
            return Err(format!("{} is shipped and read only: change a copy.", self.name));
        }
        Ok(())
    }

    /// Set (`Some`) or clear the master new slots of `kind` start with. `true` = changed.
    pub fn set_start(&mut self, kind: &str, master: Option<&str>) -> Result<bool, String> {
        self.may_change()?;
        if !valid_kind(kind) {
            return Err(format!("'{kind}' is no kind of slot"));
        }
        let before = self.starts.get(kind).cloned();
        match master {
            Some(m) if !self.masters.iter().any(|x| x == m) => return Err(format!("{m} is no master of {}", self.name)),
            Some(m) => {
                self.starts.insert(kind.into(), m.into());
            }
            None => {
                self.starts.remove(kind);
            }
        }
        Ok(before.as_deref() != master)
    }
}

impl Bundle {
    /// Add `master` at the end of the bundle (#1186): refused on a shipped bundle, for an address that is no master and
    /// when the bundle holds it already – a bundle holds a master once. Whether another bundle holds it is the universe's
    /// rule (`save_problems`).
    pub fn add_master(&mut self, master: &str) -> Result<(), String> {
        self.may_change()?;
        if master_id(master).is_none() {
            return Err(format!("'{master}' is no master ({KIND}:<id>)"));
        }
        if self.masters.iter().any(|m| m == master) {
            return Err(format!("{master} is in {} already: a bundle holds a master once", self.name));
        }
        self.masters.push(master.into());
        Ok(())
    }

    /// Take `master` out of the bundle (#1186), and out of the starts it was: refused on a shipped bundle and for one it
    /// does not hold.
    pub fn remove_master(&mut self, master: &str) -> Result<(), String> {
        self.may_change()?;
        if !self.masters.iter().any(|m| m == master) {
            return Err(format!("{master} is no master of {}", self.name));
        }
        self.masters.retain(|m| m != master);
        self.starts.retain(|_, m| m != master);
        Ok(())
    }
}

/// The universe's bundles together: each valid, ids and names once, a master in one bundle only.
pub fn set_problems(all: &[Bundle]) -> Vec<String> {
    let mut p: Vec<String> = all.iter().flat_map(|b| b.problems().into_iter().map(move |x| format!("{}: {x}", b.id))).collect();
    for (i, b) in all.iter().enumerate() {
        p.extend(b.clashes(&all[..i]));
    }
    p
}

impl Bundle {
    /// What this bundle takes that one of `others` has already: its id, its name (case-blind), one of its masters.
    pub fn clashes(&self, others: &[Bundle]) -> Vec<String> {
        let mut p = Vec::new();
        let name = self.name.trim().to_lowercase();
        if others.iter().any(|o| o.id == self.id) {
            p.push(format!("the bundle id {} is taken twice", self.id));
        }
        if others.iter().any(|o| o.name.trim().to_lowercase() == name) {
            p.push(format!("the bundle name {} is taken twice", self.name.trim()));
        }
        let mut home: HashMap<&str, &str> = HashMap::new();
        for o in others.iter().filter(|o| o.id != self.id) {
            for m in &o.masters {
                home.entry(m).or_insert(&o.id);
            }
        }
        for m in &self.masters {
            if let Some(other) = home.get(m.as_str()) {
                p.push(format!("{m} is in {other} and in {}: a master is in one bundle", self.id));
            }
        }
        p
    }

    /// Everything that keeps this from being stored as the bundle `id` (empty = valid): its own problems, its clashes
    /// with the universe's other bundles, a master it names that is none (`masters` = the masters there are; `None` =
    /// not asked), and a change to a shipped one or a bundle that calls itself shipped (`before` = the stored one).
    pub fn save_problems(&self, id: &str, others: &[Bundle], masters: Option<&[String]>, before: Option<&Bundle>) -> Vec<String> {
        let mut p = self.problems();
        if self.id != id {
            p.push(format!("the bundle's id is {}, its key's {id}", self.id));
        }
        let others: Vec<Bundle> = others.iter().filter(|o| o.id != id).cloned().collect();
        p.extend(self.clashes(&others));
        if let Some(known) = masters {
            for m in self.masters.iter().filter(|m| master_id(m).is_some() && !known.contains(m)) {
                p.push(format!("{m} is no master"));
            }
        }
        let unshipped = || format!("{} is not shipped: only the platform ships a bundle", self.name);
        match before {
            Some(was) if was.factory && was != self => p.extend(was.may_change().err()),
            Some(was) if self.factory && !was.factory => p.push(unshipped()),
            None if self.factory => p.push(unshipped()),
            _ => {}
        }
        p
    }
}

/// What the server's `/validate` sends with a bundle (kind `canvas-bundles`, as its `content`): the universe's other
/// bundles, the masters there are, the stored bundle it replaces.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleContext {
    #[serde(default)]
    pub bundles: Vec<Bundle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub masters: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Bundle>,
}

/// The id of the level whose `Uses` the universe keeps (the catalog meta entry `canvases`); a toon's and a chapter's
/// are their own addresses.
pub const UNIVERSE: &str = "universe";

/// the `home` of a canvas kept in the Library (deck-spores `authoring::LIBRARY`): the home of every master
pub const LIBRARY: &str = "library";

/// A stored master's own fields (the canvas document's head, deck-spores `CanvasDoc`) as the catalog keeps it under
/// `id` (its address without `generator:`); empty = valid. Its weave's checks are the spore contract's.
pub fn master_problems(id: &str, doc: &serde_json::Value) -> Vec<String> {
    let mut p = Vec::new();
    if !valid_id(id) {
        p.push(format!("'{id}' is no master id (a-z, 0-9, _ . -, at most 64)"));
    }
    let Some(o) = doc.as_object() else {
        return vec!["a master is a canvas document (an object)".into()];
    };
    match o.get("id").and_then(|v| v.as_str()) {
        Some(address) if master_id(address) == Some(id) => {}
        Some(address) => p.push(format!("the canvas's address is {address}, its key's {KIND}:{id}")),
        None => p.push(format!("a master names its address ({KIND}:{id})")),
    }
    if !o.get("canvas").and_then(|v| v.as_u64()).is_some_and(|n| n > 0) {
        p.push("canvas is the document's format (a whole number)".into());
    }
    if o.get("version").and_then(|v| v.as_u64()).is_none() {
        p.push("version is the canvas's change count (a whole number)".into());
    }
    if !o.get("name").and_then(|v| v.as_str()).is_some_and(|n| !n.trim().is_empty()) {
        p.push("a master has a name".into());
    }
    if o.get("home").and_then(|v| v.as_str()) != Some(LIBRARY) {
        p.push(format!("a master's home is the Library (\"{LIBRARY}\"): a slot's own canvas is no master until it is made one"));
    }
    p
}

impl Uses {
    /// nothing of its own: the level takes its parent's as they are
    pub fn is_empty(&self) -> bool {
        self.add.is_empty() && self.leave.is_empty()
    }

    /// Everything that keeps it from being a level's uses (empty = valid). `top` = the universe, which leaves nothing.
    pub fn problems(&self, top: bool) -> Vec<String> {
        let mut p = Vec::new();
        let mut seen = HashSet::new();
        for id in self.add.iter().chain(&self.leave) {
            if !valid_id(id) {
                p.push(format!("'{id}' is no bundle id"));
            } else if !seen.insert(id.as_str()) {
                p.push(format!("{id} is named twice"));
            }
        }
        if top && !self.leave.is_empty() {
            p.push("the universe has no parent to leave a bundle of".into());
        }
        p
    }

    /// Add (`on`) or leave out a bundle at this level, against what the parent uses (`inherited`): a bundle the parent
    /// uses is left out rather than added, one it does not use is added. `true` = changed.
    pub fn switch(&mut self, bundle: &str, on: bool, inherited: &[String]) -> Result<bool, String> {
        if !valid_id(bundle) {
            return Err(format!("'{bundle}' is no bundle id"));
        }
        let before = self.clone();
        self.add.retain(|b| b != bundle);
        self.leave.retain(|b| b != bundle);
        let from_parent = inherited.iter().any(|b| b == bundle);
        match (on, from_parent) {
            (true, false) => self.add.push(bundle.into()),
            (false, true) => self.leave.push(bundle.into()),
            _ => {}
        }
        Ok(*self != before)
    }
}

/// The bundles in use at the last of `levels` (the universe first, then the toon, then the chapter), nearest first: a
/// level's own additions in their order, then what it inherits. A bundle left out at a level is gone below it until a
/// lower level adds it again.
pub fn used(levels: &[&Uses]) -> Vec<String> {
    let mut by: Vec<(usize, usize, String)> = Vec::new();
    for (depth, uses) in levels.iter().enumerate() {
        by.retain(|(_, _, b)| !uses.leave.contains(b) && !uses.add.contains(b));
        by.extend(uses.add.iter().enumerate().map(|(i, b)| (depth, i, b.clone())));
    }
    by.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    by.into_iter().map(|(_, _, b)| b).collect()
}

/// The master a new slot of `kind` starts with at the last of `levels`: the nearest bundle in use that names a start
/// for it, with that bundle. `None` = no bundle in use has one: the slot starts empty.
pub fn start<'a>(bundles: &'a [Bundle], levels: &[&Uses], kind: &str) -> Option<(&'a Bundle, &'a str)> {
    used(levels).iter().find_map(|id| {
        let bundle = bundles.iter().find(|b| &b.id == id)?;
        Some((bundle, bundle.starts.get(kind)?.as_str()))
    })
}

/// The scene a new scene starts as a copy of at the last of `levels`: the nearest bundle in use that names a starter,
/// with its address (`scene:<id>`). `None` = no bundle in use names one: the Library's own Starter stands.
pub fn starter<'a>(bundles: &'a [Bundle], levels: &[&Uses]) -> Option<(&'a Bundle, &'a str)> {
    used(levels).iter().find_map(|id| {
        let bundle = bundles.iter().find(|b| &b.id == id)?;
        Some((bundle, bundle.starter.as_deref()?))
    })
}

/// A new bundle `id` named `name` among `all`: a valid id no bundle has, a name none has (regardless of case).
pub fn named_bundle(all: &[Bundle], id: &str, name: &str) -> Result<Bundle, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a bundle has a name".into());
    }
    if all.iter().any(|b| b.name.trim().eq_ignore_ascii_case(name)) {
        return Err(format!("a bundle is named {name} already"));
    }
    if !valid_id(id) {
        return Err(format!("'{id}' is no bundle id (a-z, 0-9, _ . -, at most 64)"));
    }
    if all.iter().any(|b| b.id == id) {
        return Err(format!("canvas-bundle:{id} is taken: give the bundle another id"));
    }
    Ok(Bundle { id: id.into(), name: name.into(), factory: false, masters: Vec::new(), starts: BTreeMap::new(), starter: None })
}

/// The id a bundle named `name` is given: its name as a slug, made unique among `all`.
pub fn bundle_id(all: &[Bundle], name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let base: String = slug.trim_end_matches('-').chars().take(60).collect();
    let base = if base.is_empty() { "bundle".to_string() } else { base.trim_end_matches('-').to_string() };
    let mut id = base.clone();
    let mut n = 2;
    while all.iter().any(|b| b.id == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// A new bundle named `name`, its id one no bundle in `all` has.
pub fn new_bundle(all: &[Bundle], name: &str) -> Result<Bundle, String> {
    named_bundle(all, &bundle_id(all, name.trim()), name)
}

/// Rename the bundle `id` among `all`. `true` = changed.
pub fn rename(all: &mut [Bundle], id: &str, name: &str) -> Result<bool, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a bundle has a name".into());
    }
    if all.iter().any(|b| b.id != id && b.name.trim().eq_ignore_ascii_case(name)) {
        return Err(format!("a bundle is named {name} already"));
    }
    let bundle = all.iter_mut().find(|b| b.id == id).ok_or_else(|| format!("{id} is no bundle"))?;
    bundle.may_change()?;
    if bundle.name == name {
        return Ok(false);
    }
    bundle.name = name.into();
    Ok(true)
}

/// Move `master` into the bundle `to` (at its end): out of the bundle that held it, and out of the starts it was there.
/// A shipped bundle neither gives nor takes. `true` = changed.
pub fn move_master(all: &mut [Bundle], master: &str, to: &str) -> Result<bool, String> {
    if master_id(master).is_none() {
        return Err(format!("'{master}' is no master (generator:<id>)"));
    }
    let target = all.iter().position(|b| b.id == to).ok_or_else(|| format!("{to} is no bundle"))?;
    let from = all.iter().position(|b| b.masters.iter().any(|m| m == master));
    if from == Some(target) {
        return Ok(false);
    }
    all[target].may_change()?;
    if let Some(from) = from {
        let old = &mut all[from];
        old.may_change()?;
        old.masters.retain(|m| m != master);
        old.starts.retain(|_, m| m != master);
    }
    all[target].masters.push(master.into());
    Ok(true)
}

/// the kind word of an output made of parts: a scene (a blocking), whose parts are its shots
pub const MADE_OF_PARTS: &str = "scene";

/// Why a run for one part of an output of `kind` (the word its canvas's output yields) cannot be (MASTERS.md rule 11,
/// qualifier 1): only an output made of parts runs one part alone; a file (a video, a picture, a song) is always made
/// whole. `None` = it can.
pub fn part_run_problem(kind: Option<&str>) -> Option<String> {
    match kind {
        Some(MADE_OF_PARTS) => None,
        Some(kind) => Some(format!("A {kind} is a file: it is always made whole, so it runs for all shots.")),
        None => Some("The canvas has no output: nothing to run for one shot.".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V1: &str = "0123456789abcdef";
    const V2: &str = "fedcba9876543210";

    fn bundle(id: &str, masters: &[&str], starts: &[(&str, &str)]) -> Bundle {
        Bundle {
            id: id.into(),
            name: id.replace('-', " "),
            factory: false,
            masters: masters.iter().map(|m| format!("generator:{m}")).collect(),
            starts: starts.iter().map(|(k, m)| (k.to_string(), format!("generator:{m}"))).collect(),
            starter: None,
        }
    }

    fn uses(add: &[&str], leave: &[&str]) -> Uses {
        Uses { add: add.iter().map(|s| s.to_string()).collect(), leave: leave.iter().map(|s| s.to_string()).collect() }
    }

    fn all() -> Vec<Bundle> {
        vec![
            bundle("shipped", &["render", "ink"], &[("video", "render")]),
            bundle("cat-pope-noir", &["shot-picture", "script-to-scene"], &[("still", "shot-picture"), ("scene", "script-to-scene")]),
            bundle("rough", &["shot-sketch"], &[("still", "shot-sketch")]),
        ]
    }

    #[test]
    fn a_toon_that_uses_a_bundle_starts_its_new_slots_there_and_another_toon_does_not() {
        let all = all();
        let universe = uses(&["shipped"], &[]);
        let catpope = uses(&["cat-pope-noir"], &[]);
        let other = Uses::default();
        let chapter = Uses::default();
        assert_eq!(start(&all, &[&universe, &catpope, &chapter], "still").map(|(b, m)| (b.id.as_str(), m)), Some(("cat-pope-noir", "generator:shot-picture")));
        assert_eq!(start(&all, &[&universe, &other, &chapter], "still"), None, "the other toon's new picture slot starts empty");
        assert_eq!(start(&all, &[&universe, &other, &chapter], "video").map(|(_, m)| m), Some("generator:render"), "the universe's bundle reaches every toon");
    }

    #[test]
    fn the_nearest_level_wins_and_a_level_can_leave_its_parents_bundle_out() {
        let all = all();
        let universe = uses(&["shipped", "rough"], &[]);
        let toon = uses(&["cat-pope-noir"], &[]);
        assert_eq!(used(&[&universe, &toon]), ["cat-pope-noir", "shipped", "rough"]);
        assert_eq!(start(&all, &[&universe, &toon], "still").map(|(_, m)| m), Some("generator:shot-picture"), "the toon's bundle is nearer than the universe's");
        let chapter = uses(&["rough"], &[]);
        assert_eq!(start(&all, &[&universe, &toon, &chapter], "still").map(|(_, m)| m), Some("generator:shot-sketch"), "the chapter adds rough again and it is nearest");
        let chapter = uses(&[], &["cat-pope-noir"]);
        assert_eq!(start(&all, &[&universe, &toon, &chapter], "still").map(|(_, m)| m), Some("generator:shot-sketch"), "left out at the chapter, the universe's rough is next");
        let toon = uses(&[], &["rough", "shipped"]);
        assert_eq!(used(&[&universe, &toon]), Vec::<String>::new());
        let chapter = uses(&["shipped"], &[]);
        assert_eq!(used(&[&universe, &toon, &chapter]), ["shipped"], "a lower level takes back what its parent left out");
    }

    #[test]
    fn switching_a_bundle_adds_or_leaves_it_out_against_the_parent() {
        let inherited = vec!["shipped".to_string()];
        let mut toon = Uses::default();
        assert!(toon.switch("cat-pope-noir", true, &inherited).unwrap());
        assert!(toon.switch("shipped", false, &inherited).unwrap());
        assert_eq!(toon, uses(&["cat-pope-noir"], &["shipped"]));
        assert!(!toon.switch("cat-pope-noir", true, &inherited).unwrap(), "on twice changes nothing");
        assert!(toon.switch("shipped", true, &inherited).unwrap());
        assert!(toon.switch("cat-pope-noir", false, &inherited).unwrap());
        assert_eq!(toon, Uses::default(), "back to what the parent gives: nothing of its own");
        assert!(toon.switch("Bad Id", true, &inherited).is_err());
    }

    #[test]
    fn an_instance_stays_on_the_version_it_took_when_the_master_is_saved_again() {
        let took = pin("generator:shot-picture", V1, None).unwrap();
        assert_eq!(pinned(&took, Some(&took)), Pinned::Newest);
        let saved_again = pin("generator:shot-picture", V2, None).unwrap();
        assert_eq!(pinned(&took, Some(&saved_again)), Pinned::Older { newest: saved_again.clone() });
        assert_eq!(took.version, V1, "the pin itself never moves");
        assert_eq!(pinned(&took, None), Pinned::Gone);
        assert_eq!(took.selector(KIND), format!("generator:shot-picture@{V1}"), "the placements' selector form");
        assert!(pin("generator:shot-picture", "latest", None).is_err());
        assert!(pin("video:clip", V1, None).is_err());
        assert_eq!(pin("generator:render", V1, Some("1.0.0")).unwrap().bundle_version.as_deref(), Some("1.0.0"));
    }

    #[test]
    fn a_bundle_is_checked_alone_and_in_the_set() {
        assert!(set_problems(&all()).is_empty(), "{:?}", set_problems(&all()));
        let mut bad = bundle("Bad", &["x", "x"], &[("still", "y"), ("Still", "x")]);
        bad.name = " ".into();
        bad.masters.push("video:clip".into());
        let p = bad.problems();
        assert_eq!(p.len(), 6, "{p:?}");
        let mut twice = all();
        twice.push(bundle("rough", &["shot-picture"], &[]));
        let p = set_problems(&twice);
        assert!(p.iter().any(|x| x.contains("id rough is taken twice")), "{p:?}");
        assert!(p.iter().any(|x| x.contains("a master is in one bundle")), "{p:?}");
        assert!(uses(&["a"], &["b"]).problems(true).iter().any(|x| x.contains("universe")));
        assert!(uses(&["a", "a"], &[]).problems(false).iter().any(|x| x.contains("twice")));
        let json = serde_json::to_string(&bundle("b", &[], &[])).unwrap();
        assert_eq!(json, r#"{"id":"b","name":"b"}"#, "empty parts are not stored");
    }

    #[test]
    fn a_bundle_is_stored_against_the_others_the_masters_there_are_and_the_one_it_replaces() {
        let all = all();
        let masters: Vec<String> = ["render", "ink", "shot-picture", "script-to-scene", "shot-sketch"].iter().map(|m| format!("generator:{m}")).collect();
        let saved = all[1].clone();
        assert!(saved.save_problems("cat-pope-noir", &all, Some(&masters), Some(&saved)).is_empty(), "saved again over itself");
        let p = saved.save_problems("other", &all, Some(&masters[..1]), None);
        assert!(p.iter().any(|x| x.contains("its key's other")), "{p:?}");
        assert!(p.iter().any(|x| x == "generator:shot-picture is no master"), "{p:?}");
        let mut grabbed = bundle("winter", &["shot-sketch"], &[]);
        grabbed.name = "Rough".into();
        let p = grabbed.save_problems("winter", &all, None, None);
        assert_eq!(p.len(), 2, "the name case-blind and the master of rough: {p:?}");
        let mut shipped = all[0].clone();
        shipped.factory = true;
        let mut changed = shipped.clone();
        changed.name = "Mine".into();
        assert!(changed.save_problems("shipped", &all, None, Some(&shipped)).iter().any(|x| x.contains("read only")));
        assert!(shipped.save_problems("shipped", &all, None, Some(&shipped)).is_empty(), "a shipped one saved unchanged");
        assert!(shipped.save_problems("shipped", &all, None, Some(&all[0])).iter().any(|x| x.contains("only the platform ships")));
        assert!(shipped.save_problems("shipped", &all, None, None).iter().any(|x| x.contains("only the platform ships")));
        let context: BundleContext = serde_json::from_str(r#"{"bundles":[{"id":"a","name":"A"}],"masters":["generator:x"]}"#).unwrap();
        assert_eq!((context.bundles.len(), context.masters.map(|m| m.len()), context.before), (1, Some(1), None));
    }

    #[test]
    fn a_master_is_a_library_canvas_stored_under_its_address() {
        let doc = serde_json::json!({ "canvas": 1, "id": "generator:shot-picture", "name": "Shot picture", "home": "library", "version": 3, "spores": [] });
        assert!(master_problems("shot-picture", &doc).is_empty(), "{:?}", master_problems("shot-picture", &doc));
        let p = master_problems("other", &doc);
        assert_eq!(p, ["the canvas's address is generator:shot-picture, its key's generator:other"]);
        let slot = serde_json::json!({ "canvas": 0, "id": "generator:x", "name": " ", "home": "story:3/story-25", "version": "1" });
        assert_eq!(master_problems("x", &slot).len(), 4, "{:?}", master_problems("x", &slot));
        assert_eq!(master_problems("Bad Id", &serde_json::json!([])).len(), 1, "not an object says only that");
    }

    #[test]
    fn a_bundle_is_made_named_and_a_master_moved_but_a_shipped_one_stays() {
        let mut all = all();
        all[0].factory = true;
        let made = new_bundle(&all, "Cat Pope noir").unwrap_err();
        assert!(made.contains("named Cat Pope noir already") || made.contains("cat pope noir"), "{made}");
        let made = new_bundle(&all, " Winter, rough! ").unwrap();
        assert_eq!((made.id.as_str(), made.name.as_str()), ("winter-rough", "Winter, rough!"));
        all.push(made);
        assert!(rename(&mut all, "winter-rough", "Winter").unwrap());
        assert!(rename(&mut all, "winter-rough", "rough").is_err(), "names are taken case-blind");
        assert!(move_master(&mut all, "generator:shot-picture", "winter-rough").unwrap());
        assert!(!all[1].masters.iter().any(|m| m == "generator:shot-picture"));
        assert!(!all[1].starts.contains_key("still"), "the start it was goes with it");
        assert!(!move_master(&mut all, "generator:shot-picture", "winter-rough").unwrap());
        assert!(all[3].set_start("still", Some("generator:shot-picture")).unwrap());
        assert!(all[3].set_start("still", Some("generator:render")).is_err(), "a start is one of the bundle's masters");
        assert!(move_master(&mut all, "generator:render", "winter-rough").unwrap_err().contains("read only"));
        assert!(move_master(&mut all, "generator:shot-sketch", "shipped").unwrap_err().contains("read only"));
        assert!(rename(&mut all, "shipped", "Mine").unwrap_err().contains("read only"));
        assert!(set_problems(&all).is_empty(), "{:?}", set_problems(&all));
    }

    #[test]
    fn a_master_is_added_to_a_bundle_once_and_taken_out_with_its_start() {
        let mut b = bundle("noir", &["a"], &[("still", "a")]);
        b.add_master("generator:b").unwrap();
        assert_eq!(b.masters, ["generator:a", "generator:b"]);
        assert!(b.add_master("generator:b").unwrap_err().contains("a bundle holds a master once"));
        assert!(b.add_master("render").unwrap_err().contains("no master"));
        b.remove_master("generator:a").unwrap();
        assert_eq!(b.masters, ["generator:b"]);
        assert!(b.starts.is_empty(), "the start it was goes with it");
        assert!(b.remove_master("generator:a").unwrap_err().contains("no master of"));
        b.factory = true;
        assert!(b.add_master("generator:c").unwrap_err().contains("read only"));
        assert!(b.remove_master("generator:b").unwrap_err().contains("read only"));
    }

    #[test]
    fn only_an_output_made_of_parts_runs_one_part_and_a_file_runs_whole() {
        assert_eq!(part_run_problem(Some("scene")), None);
        for file in ["video", "still", "sketch", "song", "audio"] {
            let problem = part_run_problem(Some(file)).unwrap();
            assert!(problem.contains("always made whole") && problem.contains(file), "{problem}");
        }
        assert!(part_run_problem(None).is_some());
    }

    #[test]
    fn a_new_scene_starts_from_the_nearest_bundle_that_names_a_starter() {
        let mut all = vec![bundle("factory", &[], &[]), bundle("noir", &[], &[]), bundle("plain", &[], &[])];
        all[0].starter = Some("scene:starter".into());
        all[1].starter = Some("scene:noir-set".into());
        let (universe, toon) = (uses(&["factory"], &[]), uses(&["noir"], &[]));
        assert_eq!(starter(&all, &[&universe]).map(|(b, s)| (b.id.as_str(), s)), Some(("factory", "scene:starter")));
        assert_eq!(starter(&all, &[&universe, &toon]).map(|(b, s)| (b.id.as_str(), s)), Some(("noir", "scene:noir-set")), "the toon's bundle is nearer");
        assert_eq!(starter(&all, &[&universe, &uses(&["plain"], &[])]).map(|(_, s)| s), Some("scene:starter"), "a bundle with no starter is passed over");
        assert_eq!(starter(&all, &[&universe, &uses(&[], &["factory"])]), None, "none in use names one");
        all[1].starter = Some("generator:x".into());
        assert!(all[1].problems().iter().any(|p| p.contains("no scene")));
    }
}
