//! A scene based on another (unification MODEL.md §2.4, §2.5): the row names its base once (`based`: the base scene's id, the
//! base's version it last took or reviewed, what follows per kind) and stores only what it changes – its overwrites – and
//! what it adds, its own holders, nodes, links, listeners and camera shots. Everything else is read through from the base.
//!
//! The core resolves such a row into a whole scene: the base as it is (itself resolved, so a chain of any length works),
//! each overwrite over it, then the row's own entities. A mark is worked out on reading and never written: an overwrite
//! whose base value is no longer the one it saw holds, marked; one whose entity left the base is kept in the row, marked,
//! and not applied. A loop of bases, a missing base and an own entity under a base's id are refused with their reason.
//! Which of a base's changes since `seen` reach the row (take, ask, never per kind) is follow.rs's, read here when the
//! base's earlier versions are at hand (`resolve_with`); keys and their states are scene_keys.rs's. The review answers
//! its listed changes one by one (`answer_change`: take it over, or keep what the row reads) and closes with `seen`
//! moving up (`reviewed`), each answer stored as an overwrite – the base is never written to.
use crate::follow::{id_of, BaseChange, Reading};
use crate::scene_camera::SceneCamera;
use crate::scene_document::{id_problem, SceneDocument};
use crate::scene_keys::{self, KeyState};
use crate::story::{is_representation_address, Follow, FollowKind, MadeBy, Version};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

/// "Based on": the base scene, the base's version last taken or reviewed, and what follows it per kind.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BasedOn {
    /// the base scene's row id, or the source representation's address for a made scene
    pub on: String,
    /// the base's version this scene last took or reviewed
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Version>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub made_by: Option<MadeBy>,
    /// every kind on ask when not given
    #[serde(default, skip_serializing_if = "Follow::is_ask")]
    pub follow: Follow,
}

/// what a scene's row reads through; none for a scene based on none and for one a canvas made, which holds its own contents
pub(crate) fn inherited_base(scene: &SceneDocument) -> Option<&BasedOn> {
    scene.based.as_ref().filter(|based| based.made_by.is_none())
}

/// One value of the base changed here.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overwrite {
    /// where, from the document's top: field names, and an entity's id in a list of entities
    /// (`["holder", "pope", "spot"]`, `["node", "space", "hue"]`, `["camera", "shot", "wide", "yaw"]`)
    pub at: Vec<String>,
    /// the value it has in this scene
    pub value: Value,
    /// the base's value when it was overwritten; none = the base had none there
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seen: Option<Value>,
}

/// An overwrite the base moved under, worked out on reading.
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    /// the scene whose overwrite it is (in a chain, any of them)
    pub scene: String,
    pub at: Vec<String>,
    pub why: Marked,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Marked {
    /// the base's value is no longer the one the overwrite saw (`now`: none = the base dropped it); the overwrite holds
    Changed { now: Option<Value> },
    /// the entity it changes left the base: the overwrite stays in the row and is not applied
    Gone,
}

/// A scene as it plays: its base and its own parts in one document, the marks on the way, the base's changes since
/// `seen` with their fate, and every key's state.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub doc: SceneDocument,
    pub marks: Vec<Mark>,
    /// this row's base's changes since the version it has seen (none without that version at hand)
    pub review: Vec<BaseChange>,
    pub keys: Vec<KeyState>,
    /// what this row stands on; none for a scene based on none
    pub base: Option<Base>,
}

/// A row's base, itself resolved, as JSON.
#[derive(Debug, Clone, PartialEq)]
pub struct Base {
    /// as it is now
    pub(crate) now: Value,
    /// as the row reads it: at the version it has `seen`, with the changes its follow settings take
    pub(crate) read: Value,
}

/// the fields an overwrite may start from
const ROOTS: [&str; 8] = ["location", "stage", "holder", "item", "node", "camera", "outputs", "curve"];
/// lists whose entries are entities, named by their `id`
const ENTITY_LISTS: [&[&str]; 5] = [&["holder"], &["item"], &["node"], &["camera", "shot"], &["camera", "move"]];
/// a document's header: never a change of the base
const HEADER: [&str; 4] = ["format", "id", "version", "toons"];

/// the scene rows a resolve reads: a base as it is now, and as it was at a version
struct Rows<'a> {
    now: &'a dyn Fn(&str) -> Option<SceneDocument>,
    then: &'a dyn Fn(&str, Version) -> Option<SceneDocument>,
}

/// `scene` with its base and its base's bases read through, `base_of` giving a scene row by its id. A scene based on none
/// is returned as it is. Each base is read as it is now.
pub fn resolve(scene: &SceneDocument, base_of: &dyn Fn(&str) -> Option<SceneDocument>) -> Result<Resolved, Vec<String>> {
    resolve_with(scene, base_of, &|_, _| None)
}

/// `resolve`, with `then_of` giving a scene row as it was at a version: a base's changes since the version a row has
/// `seen` reach it by its follow setting per kind and are listed for the review (follow.rs). A base whose seen version
/// is not at hand is read as it is now.
pub fn resolve_with(
    scene: &SceneDocument,
    now_of: &dyn Fn(&str) -> Option<SceneDocument>,
    then_of: &dyn Fn(&str, Version) -> Option<SceneDocument>,
) -> Result<Resolved, Vec<String>> {
    resolve_in(scene, &Rows { now: now_of, then: then_of }, &mut Vec::new())
}

/// what kind of a base's change a path names: keys, cameras, else pieces (a scene holds no script and no timing)
fn kind_of(at: &[String]) -> FollowKind {
    match at.first().map(String::as_str) {
        Some("curve") => FollowKind::Keys,
        Some("camera") => FollowKind::Cameras,
        _ => FollowKind::Pieces,
    }
}

/// `doc` as JSON; a curve without keys keeps its empty key list, so a key dropped with the last one is still a key dropped
fn json_of(doc: &SceneDocument) -> Value {
    let mut json: Value = doc.to_json().ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null);
    for curve in json.get_mut("curve").and_then(Value::as_object_mut).into_iter().flat_map(|c| c.values_mut()) {
        if let Value::Object(curve) = curve {
            curve.entry("key").or_insert_with(|| Value::Array(Vec::new()));
        }
    }
    json
}

fn resolve_in(scene: &SceneDocument, rows: &Rows, chain: &mut Vec<String>) -> Result<Resolved, Vec<String>> {
    let mut problems = Vec::new();
    shape_problems(scene, &mut problems);
    if !problems.is_empty() {
        return Err(problems.into_iter().map(|p| format!("{}: {p}", scene.id)).collect());
    }
    let Some(based) = inherited_base(scene) else {
        let keys = scene_keys::states(scene, scene, None, &[]);
        return Ok(Resolved { doc: scene.clone(), marks: Vec::new(), review: Vec::new(), keys, base: None });
    };
    chain.push(scene.id.clone());
    if chain.contains(&based.on) {
        let mut ring: Vec<&str> = chain[chain.iter().position(|s| *s == based.on).unwrap_or(0)..].iter().map(String::as_str).collect();
        ring.push(&based.on);
        return Err(vec![format!("\"based on\" runs in a loop: {}", ring.join(" > "))]);
    }
    let Some(base) = (rows.now)(&based.on) else {
        return Err(vec![format!("{}: it is based on '{}', which is not found", scene.id, based.on)]);
    };
    let Resolved { doc: base_doc, mut marks, .. } = resolve_in(&base, rows, chain)?;
    let now = json_of(&base_doc);
    let seen = match based.seen.filter(|v| Some(*v) != base.version).and_then(|v| (rows.then)(&based.on, v)) {
        Some(earlier) => json_of(&resolve_in(&earlier, rows, chain)?.doc),
        None => now.clone(),
    };
    let covered = |at: &[String]| scene.overwrites.iter().any(|o| at.starts_with(&o.at));
    let curve = |at: &[String]| at.first().is_some_and(|s| s == "curve");
    let (mut whole, mut review) = crate::follow::follow(&seen, &now, &based.follow, &Reading { kind_of: &kind_of, whole: &curve, covered: &covered });
    // a curve's `next` is its counter, kept by `settle`
    review.retain(|c| !HEADER.contains(&c.at[0].as_str()) && !matches!(c.at.as_slice(), [c, _, next] if c == "curve" && next == "next"));
    let read = whole.clone();

    for o in &scene.overwrites {
        match lookup(&now, &o.at) {
            None => marks.push(Mark { scene: scene.id.clone(), at: o.at.clone(), why: Marked::Gone }),
            Some(there) if !scene_keys::same(&o.at, &o.seen, &there) => marks.push(Mark { scene: scene.id.clone(), at: o.at.clone(), why: Marked::Changed { now: there } }),
            Some(_) => {}
        }
        let put = match slot(&mut whole, &o.at) {
            Some(put) => {
                put(o.value.clone());
                true
            }
            None => false,
        };
        // a key the base dropped stays, as this row's own
        if let (false, Some((field, _))) = (put, scene_keys::key_at(&o.at)) {
            if let Some(Value::Array(keys)) = whole.get_mut("curve").and_then(|c| c.get_mut(field)).and_then(|c| c.get_mut("key")) {
                keys.push(o.value.clone());
            }
        }
    }
    // A changed print cannot use preparation inherited from a different image.
    if let Some(parts) = whole.get_mut("item").and_then(Value::as_array_mut) {
        let originals: HashMap<_, _> = now["item"].as_array().into_iter().flatten()
            .filter_map(|part| Some((part["id"].as_str()?, part))).collect();
        for part in parts.iter_mut().filter(|part| part["kind"] == "target") {
            if part["id"].as_str().and_then(|id| originals.get(id)).is_some_and(|base_part| {
                part["image"] != base_part["image"] && part["recognition"] == base_part["recognition"]
            }) {
                part.as_object_mut().expect("a target is an object").remove("recognition");
            }
        }
    }
    scene_keys::settle(&mut whole, &scene.overwrites);
    let mut doc = SceneDocument::from_value(whole).map_err(|e| vec![format!("{}: its overwrites leave no readable scene: {e:#}", scene.id)])?;

    let who = |kind: &str, id: &str| format!("{}: {kind} '{id}' is the base's already – change it by an overwrite", scene.id);
    let mut taken: HashSet<String> = doc.holders.iter().map(|h| h.id.clone()).chain(doc.location_placeholder().map(|p| p.id.clone())).collect();
    for h in &scene.holders {
        if !taken.insert(h.id.clone()) {
            problems.push(who("holder", &h.id));
        }
    }
    let mut nodes: HashSet<String> = doc.nodes.iter().map(|n| n.id.clone()).collect();
    for n in &scene.nodes {
        if !nodes.insert(n.id.clone()) {
            problems.push(who("node", &n.id));
        }
    }
    match (&mut doc.camera, &scene.camera) {
        (_, None) => {}
        (None, Some(own)) => doc.camera = Some(own.clone()),
        (Some(cam), Some(own)) => {
            let settings = SceneCamera { shots: Vec::new(), moves: Vec::new(), ..own.clone() };
            if settings != SceneCamera::default() {
                problems.push(format!("{}: camera: its settings are the base's – change them by an overwrite; its own are shots and moves", scene.id));
            }
            let mut shots: HashSet<String> = cam.shots.iter().map(|s| s.id.clone()).collect();
            for s in &own.shots {
                if shots.insert(s.id.clone()) {
                    cam.shots.push(s.clone());
                } else {
                    problems.push(who("camera shot", &s.id));
                }
            }
            let mut moves: HashSet<String> = cam.moves.iter().map(|m| m.id.clone()).collect();
            for m in &own.moves {
                if moves.insert(m.id.clone()) {
                    cam.moves.push(m.clone());
                } else {
                    problems.push(who("camera move", &m.id));
                }
            }
        }
    }
    for address in scene.curves.keys() {
        match scene_keys::entity(&scene_keys::path(address)) {
            Some((list, id)) if scene_keys::has(scene, list, id) => {}
            _ => problems.push(format!("{}: curve on '{address}' keys a field of the base's – key it by an overwrite", scene.id)),
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    doc.id = scene.id.clone();
    doc.version = scene.version;
    doc.toons = scene.toons.clone();
    doc.parts.extend(scene.parts.iter().cloned());
    doc.holders.extend(scene.holders.iter().cloned());
    doc.check_item_placements(false, &mut problems);
    if !problems.is_empty() {
        return Err(problems);
    }
    doc.listeners.extend(scene.listeners.iter().cloned());
    doc.nodes.extend(scene.nodes.iter().cloned());
    doc.links.extend(scene.links.iter().cloned());
    doc.curves.extend(scene.curves.iter().map(|(a, c)| (a.clone(), c.clone())));
    // a curve the row keeps for a field whose entity left the base: kept in the row, marked, not played
    let gone: Vec<String> = doc.curves.keys().filter(|a| scene_keys::missing(&doc, &scene_keys::path(a)).is_some()).cloned().collect();
    for address in gone {
        doc.curves.remove(&address);
        let at = vec!["curve".to_string(), address];
        marks.retain(|m| !(m.scene == scene.id && m.at == at));
        marks.push(Mark { scene: scene.id.clone(), at, why: Marked::Gone });
    }
    let keys = scene_keys::states(scene, &doc, Some(&now), &marks);
    chain.pop();
    Ok(Resolved { doc, marks, review, keys, base: Some(Base { now, read }) })
}

/// How a mark is cleared (U2: "take the base's", "keep mine").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clear {
    TakeBase,
    KeepMine,
}

/// Clears the mark of the row's overwrite at `at`, `shown` being the row resolved. Keep mine makes what the base holds
/// there now the overwrite's `seen` – none for a key the base dropped, which so stays as an own key. Take the base's
/// deletes the overwrite; where the row still reads an older base there (its follow setting asks or never takes), the
/// base's value now is held instead, as a value that is its own `seen`: the one change is taken, the rest of the review
/// waits. False: no overwrite there, or (keep mine) its entity left the base.
pub fn clear_mark(row: &mut SceneDocument, shown: &Resolved, at: &[String], how: Clear) -> bool {
    let Some(i) = row.overwrites.iter().position(|o| o.at == at) else { return false };
    let there = |doc: &Value| lookup(doc, at);
    let now = shown.base.as_ref().and_then(|b| there(&b.now));
    match (how, now) {
        (Clear::KeepMine, Some(now)) => row.overwrites[i].seen = now,
        (Clear::KeepMine, None) => return false,
        (Clear::TakeBase, Some(Some(now))) if shown.base.as_ref().is_some_and(|b| there(&b.read) != Some(Some(now.clone()))) => {
            row.overwrites[i] = Overwrite { at: at.to_vec(), value: now.clone(), seen: Some(now) };
        }
        (Clear::TakeBase, _) => {
            row.overwrites.remove(i);
        }
    }
    true
}

/// How one listed change of the base is answered in the review (unification U8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewAnswer {
    /// bring the base's change over – "take", and "take once" for a kind set to never
    Take,
    /// keep what the row reads there – a change that came over by itself undone, a waiting or held-back one kept out
    Keep,
}

/// Answers one change of the base's review (U8). `Take` writes the base's value now as an overwrite that saw it, so
/// the change leaves the review and no mark shows (a key so taken counts as the base's own again). `Keep` writes what
/// the row reads there as an overwrite that saw the base's value now: the value stays and nothing is marked. Neither
/// answer moves `seen` nor the follow setting, and a change not answered waits on the next version too. Refused, the
/// row untouched: a path no change waits at (or an overwrite already answers), `Take` where the base dropped the
/// value (a removal is taken with the review, `reviewed`), `Keep` where the base added it (held back it is already –
/// 'never' keeps it out), and an answer the row's own check refuses.
pub fn answer_change(row: &mut SceneDocument, shown: &Resolved, at: &[String], how: ReviewAnswer) -> Result<(), String> {
    let Some(change) = shown.review.iter().find(|c| c.at == at) else {
        return Err("no change of the base waits there".into());
    };
    let (value, seen) = match how {
        ReviewAnswer::Take => {
            let Some(now) = &change.now else {
                return Err("the base dropped it there: a removal is taken with the review".into());
            };
            (now.clone(), change.now.clone())
        }
        ReviewAnswer::Keep => {
            let Some(was) = &change.was else {
                return Err("the base added it there: held back it is already – 'never' keeps it out".into());
            };
            (was.clone(), change.now.clone())
        }
    };
    let mut edited = row.clone();
    match edited.overwrites.iter_mut().find(|o| o.at == at) {
        Some(o) => {
            o.value = value;
            o.seen = seen;
        }
        None => edited.overwrites.push(Overwrite { at: at.to_vec(), value, seen }),
    }
    let problems = edited.check();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    *row = edited;
    Ok(())
}

/// The review ends (U8's "leave all waiting"): `seen` moves up to the base's version now. As moving `seen` would let
/// every listed change arrive, each change the row does not take – the waiting and the held-back – is first pinned as
/// an overwrite of what the row reads there, so the scene does not move; the taken need nothing. Answered changes
/// stand as their overwrites left them. Refused, the row untouched: a change the base added under a kind that does
/// not take it (nothing held it that a pin could keep; take it or the review stays open), and what the row's own
/// check refuses. False: no inherited base, or its version is not at hand. True when the row changed.
pub fn reviewed(row: &mut SceneDocument, shown: &Resolved) -> Result<bool, String> {
    let version = shown
        .base
        .as_ref()
        .and_then(|b| b.now.get("version"))
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok());
    let (Some(version), Some(_)) = (version, row.based.as_ref().filter(|b| b.made_by.is_none())) else {
        return Ok(false);
    };
    let mut edited = row.clone();
    for c in &shown.review {
        if c.fate == crate::follow::Fate::Taken || edited.overwrites.iter().any(|o| c.at.starts_with(&o.at)) {
            continue;
        }
        let Some(was) = &c.was else {
            return Err(format!("{}: the base added it there – take it or the review stays open", c.at.join(" > ")));
        };
        edited.overwrites.push(Overwrite { at: c.at.clone(), value: was.clone(), seen: c.now.clone() });
    }
    let problems = edited.check();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    let pinned = edited.overwrites.len() != row.overwrites.len();
    *row = edited;
    let based = row.based.as_mut().expect("checked above");
    let moved = based.seen != Some(version);
    based.seen = Some(version);
    Ok(pinned || moved)
}

/// inside `curve` a field's curve and its key list are never made up on the way: a missing one is gone
fn in_curve(at: &[String], i: usize) -> bool {
    i >= 1 && at[0] == "curve"
}

/// The value at `at` in `doc`, read without changing it: none = an entity on the way is gone (or the value there is no
/// longer a field holder); `Some(None)` = no value there. A field missing on the way reads as an empty one, as `slot`
/// makes it; a key missing from its curve is no value there (the base dropped it). Every overwrite over a base reads
/// through it – a canvas instance's over its master too (deck-spores).
pub fn lookup(doc: &Value, at: &[String]) -> Option<Option<Value>> {
    let (last, path) = at.split_last()?;
    let mut here = Some(doc);
    for (i, seg) in path.iter().enumerate() {
        here = match here {
            None if in_curve(at, i) => return None,
            None => None,
            Some(Value::Object(fields)) => match fields.get(seg) {
                None if in_curve(at, i) => return None,
                v => v,
            },
            Some(Value::Array(list)) => Some(list.iter().find(|e| id_of(e).as_deref() == Some(seg))?),
            Some(_) => return None,
        };
    }
    match here {
        None => Some(None),
        Some(Value::Object(fields)) => Some(fields.get(last).cloned()),
        Some(Value::Array(list)) => match list.iter().find(|e| id_of(e).as_deref() == Some(last)) {
            Some(e) => Some(Some(e.clone())),
            None if scene_keys::key_at(at).is_some() => Some(None),
            None => None,
        },
        Some(_) => None,
    }
}

/// Puts `value` at the place `at` names in `doc`, as an overwrite lands; false = an entity on the way is gone.
pub fn put(doc: &mut Value, at: &[String], value: Value) -> bool {
    match slot(doc, at) {
        Some(put) => {
            put(value);
            true
        }
        None => false,
    }
}

/// how to put a value at the place `at` names in `doc`; none = an entity on the way is gone (or the value there is no
/// longer a field holder)
fn slot<'a>(doc: &'a mut Value, at: &[String]) -> Option<Box<dyn FnOnce(Value) + 'a>> {
    let (last, path) = at.split_last()?;
    let mut here = doc;
    for (i, seg) in path.iter().enumerate() {
        here = match here {
            Value::Object(fields) => {
                if in_curve(at, i) && !fields.contains_key(seg) {
                    return None;
                }
                fields.entry(seg.clone()).or_insert_with(|| Value::Object(Default::default()))
            }
            Value::Array(list) => list.iter_mut().find(|e| id_of(e).as_deref() == Some(seg))?,
            _ => return None,
        };
    }
    match here {
        Value::Object(fields) => {
            let key = last.clone();
            Some(Box::new(move |v| {
                fields.insert(key, v);
            }))
        }
        Value::Array(list) => {
            let entry = list.iter_mut().find(|e| id_of(e).as_deref() == Some(last))?;
            Some(Box::new(move |v| *entry = v))
        }
        _ => None,
    }
}

/// What the core refuses in a row's "based on" and overwrites without reading its base (`check` says these).
pub fn shape_problems(scene: &SceneDocument, out: &mut Vec<String>) {
    let Some(based) = inherited_base(scene) else {
        if let Some(BasedOn { on, made_by: Some(made_by), .. }) = &scene.based {
            if !is_representation_address(on) {
                out.push("based on: a made scene's source must be a representation id or chapter:<n>.<id>".into());
            }
            made_by.problems("based on", out);
        }
        if !scene.overwrites.is_empty() {
            out.push("overwrite: a scene based on no other has nothing to overwrite".into());
        }
        return;
    };
    if let Some(why) = id_problem(&based.on) {
        out.push(format!("based on: {why}"));
    } else if based.on == scene.id {
        out.push(format!("\"based on\" runs in a loop: {0} > {0}", scene.id));
    }
    if scene.location.is_some() {
        out.push("location: a scene based on another takes its location from the base – change it by an overwrite".into());
    }
    if scene.stage != crate::scene::StageSettings::default() {
        out.push("stage: a scene based on another takes its stage from the base – change it by an overwrite".into());
    }
    if scene.outputs.is_some() {
        out.push("outputs: a scene based on another takes its outputs from the base – change them by an overwrite".into());
    }
    let mut paths: Vec<&[String]> = Vec::new();
    for o in &scene.overwrites {
        let at = o.at.join(" > ");
        let who = format!("overwrite at {}", if at.is_empty() { "nothing" } else { &at });
        if o.at.is_empty() || o.at.iter().any(|s| s.is_empty()) {
            out.push(format!("{who}: `at` names a field from the document's top, none empty"));
            continue;
        }
        if !ROOTS.contains(&o.at[0].as_str()) {
            out.push(format!("{who}: a scene changes its base's {} only", ROOTS.join(", ")));
        } else if o.at[0] == "curve" {
            scene_keys::overwrite_problems(o, &who, out);
        } else if ENTITY_LISTS.iter().any(|l| l.len() == o.at.len() && l.iter().zip(&o.at).all(|(a, b)| a == b)) {
            out.push(format!("{who}: a list of entities is not overwritten whole – change one by its id, or add your own"));
        } else if o.at.last().is_some_and(|s| s == "id") {
            out.push(format!("{who}: an id names its entity and is not overwritten"));
        }
        match paths.iter().find(|p| p.len().min(o.at.len()) > 0 && p.iter().zip(&o.at).all(|(a, b)| a == b)) {
            Some(p) if p.len() == o.at.len() => out.push(format!("{who}: overwritten twice")),
            Some(p) => out.push(format!("{who}: lies inside or around the overwrite at {}", p.join(" > "))),
            None => paths.push(&o.at),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeMap;

    fn doc(v: Value) -> SceneDocument {
        SceneDocument::from_value(v).unwrap()
    }

    /// the canon's blocking: two members, the space, one camera shot
    fn blocking(pope_spot: Option<&str>, distance: f32, name: &str) -> SceneDocument {
        let mut holders = vec![json!({ "id": "nun", "ref": "character:nun", "spot": "spot_right" })];
        if let Some(spot) = pope_spot {
            holders.insert(0, json!({ "id": "pope", "ref": "character:catpope", "spot": spot }));
        }
        doc(json!({
            "format": 2, "id": "blocking", "version": 4, "toons": ["catpope"],
            "holder": holders,
            "stage": { "name": name },
            "node": [{ "id": "space", "kind": "space", "set": "cathedral" }],
            "camera": { "shot": [{ "id": "wide", "target": [0.0, 1.0, 0.0], "yaw": 0.0, "pitch": 5.0, "distance": distance }] }
        }))
    }

    /// a deck scene based on the blocking: the pope stands elsewhere, the wide shot is closer, a crow and a close shot are its own
    fn deck_scene() -> SceneDocument {
        doc(json!({
            "format": 2, "id": "deck", "version": 2, "toons": ["catpope"],
            "based": { "on": "blocking", "seen": 4 },
            "overwrite": [
                { "at": ["holder", "pope", "spot"], "value": "spot_centre", "seen": "spot_left" },
                { "at": ["camera", "shot", "wide", "distance"], "value": 5.3, "seen": 6.1 }
            ],
            "holder": [{ "id": "crow", "ref": "item:crow", "spot": "spot_back" }],
            "camera": { "shot": [{ "id": "close", "target": [0.0, 1.5, 0.0], "yaw": 10.0, "pitch": 0.0, "distance": 1.2 }] }
        }))
    }

    fn rows(list: Vec<SceneDocument>) -> impl Fn(&str) -> Option<SceneDocument> {
        let by_id: BTreeMap<String, SceneDocument> = list.into_iter().map(|d| (d.id.clone(), d)).collect();
        move |id| by_id.get(id).cloned()
    }

    #[test]
    fn inherited_group_accepts_own_parts_and_an_overwritten_transform() {
        let base = doc(json!({"format":2,"id":"base","version":1,"item":[{"id":"set","kind":"group","at":[1,0,0]}]}));
        let own = doc(json!({"format":2,"id":"studio","based":{"on":"base","seen":1},
            "overwrite":[{"at":["item","set","at"],"seen":[1,0,0],"value":[2,0,0]}],
            "item":[{"id":"cover","kind":"image","ref":"image:poster/cover.png","parent":"set"}]}));
        assert!(own.check().is_empty());
        let merged = resolve(&own, &rows(vec![base])).unwrap().doc;
        assert_eq!(merged.parts[0].transform.position, [2., 0., 0.]);
        assert_eq!(merged.parts[1].parent.as_deref(), Some("set"));
        assert!(merged.check().is_empty());
    }

    fn spots(d: &SceneDocument) -> Vec<(&str, &str)> {
        d.holders.iter().map(|h| (h.id.as_str(), h.spot.as_deref().unwrap_or(""))).collect()
    }

    fn shot(d: &SceneDocument, id: &str) -> f32 {
        d.camera.as_ref().unwrap().shot(id).unwrap().distance
    }

    fn at(path: &[&str]) -> Vec<String> {
        path.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_made_scene_keeps_its_provenance_and_owns_its_contents() {
        let mut row = serde_json::to_value(blocking(Some("spot_left"), 6.1, "Nave")).unwrap();
        row["based"] = json!({
            "on": "chapter:3.story-25-video", "seen": 6,
            "made_by": { "canvas": "generator:video-to-scene", "version": 2, "run": 7, "take": 2, "from": 4 }
        });
        let made = doc(row.clone());
        assert!(made.check().is_empty());
        assert_eq!(serde_json::to_value(&made).unwrap()["based"], row["based"]);
        let resolved = resolve(&made, &|_| panic!("a made scene reads its own contents")).unwrap();
        assert_eq!(resolved.doc, made);

        row["based"]["made_by"]["run"] = json!(0);
        assert_eq!(doc(row).check(), ["based on: made_by.run starts at one"]);
    }

    #[test]
    fn what_is_used_as_it_is_follows_an_overwrite_wins_an_added_entity_is_its_own() {
        let deck = deck_scene();
        assert_eq!(deck.check(), Vec::<String>::new());
        assert_eq!(SceneDocument::parse_json(&deck.to_json().unwrap()).unwrap(), deck, "the row round-trips");
        let r = resolve(&deck, &rows(vec![blocking(Some("spot_left"), 6.1, "Nave")])).unwrap();
        assert_eq!(r.marks, []);
        let d = &r.doc;
        assert_eq!((d.id.as_str(), d.version, d.based.as_ref(), d.overwrites.len()), ("deck", Some(2), None, 0));
        assert_eq!(spots(d), [("pope", "spot_centre"), ("nun", "spot_right"), ("crow", "spot_back")]);
        assert_eq!((shot(d, "wide"), shot(d, "close")), (5.3, 1.2));
        assert_eq!(d.stage.name, "Nave");
        assert_eq!(d.space().unwrap().params["set"].as_str(), Some("cathedral"));
        assert_eq!(d.check(), Vec::<String>::new());
        // the base changes what the row does not overwrite: it follows
        let r = resolve(&deck, &rows(vec![blocking(Some("spot_left"), 6.1, "Night nave")])).unwrap();
        assert_eq!((r.doc.stage.name.as_str(), r.marks.len()), ("Night nave", 0));
    }

    #[test]
    fn a_base_changed_under_an_overwrite_leaves_it_holding_with_a_mark() {
        let deck = deck_scene();
        let r = resolve(&deck, &rows(vec![blocking(Some("spot_back"), 5.4, "Nave")])).unwrap();
        assert_eq!(spots(&r.doc)[0], ("pope", "spot_centre"), "the overwrite holds");
        assert_eq!(shot(&r.doc, "wide"), 5.3);
        assert_eq!(
            r.marks,
            [
                Mark { scene: "deck".into(), at: at(&["holder", "pope", "spot"]), why: Marked::Changed { now: Some(json!("spot_back")) } },
                Mark { scene: "deck".into(), at: at(&["camera", "shot", "wide", "distance"]), why: Marked::Changed { now: Some(json!(5.4)) } },
            ]
        );
        // the pope left the base: her overwrite stays in the row, marked, and is not applied
        let r = resolve(&deck, &rows(vec![blocking(None, 6.1, "Nave")])).unwrap();
        assert_eq!(spots(&r.doc), [("nun", "spot_right"), ("crow", "spot_back")]);
        assert_eq!(r.marks, [Mark { scene: "deck".into(), at: at(&["holder", "pope", "spot"]), why: Marked::Gone }]);
        assert_eq!(deck.overwrites.len(), 2, "reading never writes into the row");
    }

    #[test]
    fn a_chain_of_three_reads_through_every_base() {
        let third = doc(json!({
            "format": 2, "id": "experience", "toons": ["catpope"],
            "based": { "on": "deck", "seen": 2, "follow": { "keys": "take", "cameras": "never" } },
            "overwrite": [{ "at": ["holder", "crow", "spot"], "value": "spot_left", "seen": "spot_back" }],
            "holder": [{ "id": "villager", "fill": { "kind": ["character"] }, "spot": "spot_right" }],
            "link": [{ "from": "space.out", "to": "space.in" }]
        }));
        assert_eq!(third.check(), Vec::<String>::new());
        let base = rows(vec![blocking(Some("spot_back"), 6.1, "Dawn nave"), deck_scene(), third.clone()]);
        let r = resolve(&third, &base).unwrap();
        assert_eq!(spots(&r.doc), [("pope", "spot_centre"), ("nun", "spot_right"), ("crow", "spot_left"), ("villager", "spot_right")]);
        assert_eq!((r.doc.stage.name.as_str(), shot(&r.doc, "wide"), shot(&r.doc, "close")), ("Dawn nave", 5.3, 1.2));
        assert_eq!(r.doc.links.len(), 1);
        assert_eq!((r.doc.id.as_str(), r.doc.version), ("experience", None));
        let marked: Vec<(&str, &str)> = r.marks.iter().map(|m| (m.scene.as_str(), m.at[1].as_str())).collect();
        assert_eq!(marked, [("deck", "pope")], "the middle scene's mark comes through the chain");
        let stored: Value = serde_json::from_str(&third.to_json().unwrap()).unwrap();
        assert_eq!(stored["based"], json!({ "on": "deck", "seen": 2, "follow": { "pieces": "ask", "keys": "take", "cameras": "never", "script": "ask", "timing": "ask" } }));
    }

    #[test]
    fn a_loop_of_bases_is_refused_with_its_reason() {
        let on = |id: &str, base: &str| doc(json!({ "format": 2, "id": id, "based": { "on": base } }));
        let ring = rows(vec![on("a", "b"), on("b", "c"), on("c", "a")]);
        assert_eq!(resolve(&on("a", "b"), &ring).unwrap_err(), ["\"based on\" runs in a loop: a > b > c > a"]);
        let tail = rows(vec![on("b", "c"), on("c", "b")]);
        assert_eq!(resolve(&on("x", "b"), &tail).unwrap_err(), ["\"based on\" runs in a loop: b > c > b"]);
        assert_eq!(on("a", "a").check(), ["\"based on\" runs in a loop: a > a"]);
        assert_eq!(resolve(&on("a", "gone"), &ring).unwrap_err(), ["a: it is based on 'gone', which is not found"]);
    }

    #[test]
    fn what_a_row_based_on_another_cannot_hold() {
        let with = |extra: Value| {
            let mut v = json!({ "format": 2, "id": "deck", "based": { "on": "blocking" } });
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            doc(v)
        };
        let base = rows(vec![blocking(Some("spot_left"), 6.1, "Nave")]);
        let own = |extra: Value| resolve(&with(extra), &base);
        assert_eq!(own(json!({ "holder": [{ "id": "pope", "ref": "item:crow" }] })).unwrap_err(), ["deck: holder 'pope' is the base's already – change it by an overwrite"]);
        assert_eq!(own(json!({ "node": [{ "id": "space", "kind": "space" }] })).unwrap_err(), ["deck: node 'space' is the base's already – change it by an overwrite"]);
        assert_eq!(
            own(json!({ "camera": { "shot": [{ "id": "wide", "target": [0, 0, 0], "yaw": 0, "pitch": 0, "distance": 1 }] } })).unwrap_err(),
            ["deck: camera shot 'wide' is the base's already – change it by an overwrite"]
        );
        assert!(own(json!({ "camera": { "height": 2.0 } })).unwrap_err()[0].contains("its own are shots and moves"));
        let broken = own(json!({ "overwrite": [{ "at": ["stage", "transition_secs"], "value": "soon" }] })).unwrap_err();
        assert!(broken[0].starts_with("deck: its overwrites leave no readable scene"), "an overwrite that leaves no scene is refused: {broken:?}");

        let said = |extra: Value| with(extra).check();
        let over = |path: Value| said(json!({ "overwrite": [{ "at": path, "value": 1 }] }));
        assert_eq!(over(json!(["holder"])), ["overwrite at holder: a list of entities is not overwritten whole – change one by its id, or add your own"]);
        assert_eq!(over(json!(["holder", "pope", "id"])), ["overwrite at holder > pope > id: an id names its entity and is not overwritten"]);
        assert_eq!(over(json!(["toons"])), ["overwrite at toons: a scene changes its base's location, stage, holder, item, node, camera, outputs, curve only"]);
        assert_eq!(over(json!([])), ["overwrite at nothing: `at` names a field from the document's top, none empty"]);
        let twice = json!({ "overwrite": [{ "at": ["stage", "name"], "value": "a" }, { "at": ["stage", "name"], "value": "b" }, { "at": ["stage"], "value": {} }] });
        assert_eq!(said(twice), ["overwrite at stage > name: overwritten twice", "overwrite at stage: lies inside or around the overwrite at stage > name"]);
        assert_eq!(said(json!({ "location": "location:dom" }))[0], "location: a scene based on another takes its location from the base – change it by an overwrite");
        assert_eq!(said(json!({ "stage": { "name": "Mine" } })), ["stage: a scene based on another takes its stage from the base – change it by an overwrite"]);
        assert_eq!(said(json!({ "based": { "on": "Nave" } }))[0], "based on: the id 'Nave' is no scene id: lowercase letters, digits, '-' and '_', starting with a letter or digit");
        let lone = doc(json!({ "format": 2, "id": "x", "overwrite": [{ "at": ["stage", "name"], "value": "a" }] }));
        assert_eq!(lone.check(), ["overwrite: a scene based on no other has nothing to overwrite"]);
        assert!(SceneDocument::parse_json(r#"{"format":2,"id":"x","based":{"on":"y","from":"z"}}"#).is_err(), "unknown fields are refused");
    }

    /// The done-when of #1105 (U8) at the core: a change of the blocking reaches one scene automatically, waits in
    /// another's review and never reaches a third – and the review answers each change take or keep, one by one.
    #[test]
    fn the_review_lists_the_bases_changes_and_answers_them_one_by_one() {
        use crate::follow::Fate;
        let spot = at(&["holder", "pope", "spot"]);
        let distance = at(&["camera", "shot", "wide", "distance"]);
        let seen_v = blocking(Some("spot_left"), 6.1, "Nave");
        let mut now = blocking(Some("spot_back"), 5.4, "Night nave");
        now.version = Some(5);
        let then = |id: &str, v: u32| (id == "blocking" && v == 4).then(|| seen_v.clone());
        let base = rows(vec![now.clone()]);
        let row = |follow: Value| doc(json!({ "format": 2, "id": "w", "based": { "on": "blocking", "seen": 4, "follow": follow } }));
        let resolve = |r: &SceneDocument| resolve_with(r, &base, &then).unwrap();
        let fate = |r: &Resolved, at: &[String]| r.review.iter().find(|c| c.at == at).map(|c| c.fate);

        // one scene takes it, one waits with it, one never sees it
        let taken = resolve(&row(json!({ "pieces": "take", "cameras": "never" })));
        assert_eq!((spots(&taken.doc)[0], taken.doc.stage.name.as_str(), shot(&taken.doc, "wide")), (("pope", "spot_back"), "Night nave", 6.1));
        assert_eq!((fate(&taken, &spot), fate(&taken, &distance)), (Some(Fate::Taken), Some(Fate::NotTaken)));
        let asked = resolve(&row(json!({})));
        assert_eq!((spots(&asked.doc)[0], shot(&asked.doc, "wide")), (("pope", "spot_left"), 6.1), "ask by default: nothing moves by itself");
        assert!(asked.review.iter().all(|c| c.fate == Fate::Waiting) && asked.review.len() == 3, "spot, stage name, distance");

        // take one waiting change: an overwrite that saw it; the rest still waits
        let mut w = row(json!({}));
        answer_change(&mut w, &asked, &spot, ReviewAnswer::Take).unwrap();
        assert_eq!(w.overwrites, [Overwrite { at: spot.clone(), value: json!("spot_back"), seen: Some(json!("spot_back")) }]);
        let r = resolve(&w);
        assert_eq!(spots(&r.doc)[0], ("pope", "spot_back"));
        assert!((fate(&r, &spot), r.marks.len()) == (None, 0), "taken: out of the review, no mark");
        assert_eq!(r.review.iter().filter(|c| c.fate == Fate::Waiting).count(), 2, "the rest still waits");

        // undo a change that came over by itself: what the row reads is kept, as an overwrite that saw the base now
        let mut t = row(json!({ "pieces": "take" }));
        answer_change(&mut t, &taken, &spot, ReviewAnswer::Keep).unwrap();
        assert_eq!((t.overwrites[0].value.clone(), t.overwrites[0].seen.clone()), (json!("spot_left"), Some(json!("spot_back"))));
        let r = resolve(&t);
        assert_eq!((spots(&r.doc)[0], r.marks.len(), fate(&r, &spot)), (("pope", "spot_left"), 0, None));

        // refused, the row untouched: nothing waits there; a removal is not taken one by one; an addition is not kept
        assert!(answer_change(&mut w, &asked, &at(&["holder", "nun", "spot"]), ReviewAnswer::Take).unwrap_err().contains("no change of the base waits"));
        let mut gone = blocking(None, 6.1, "Nave");
        gone.version = Some(5);
        let mut with_crow = serde_json::to_value(&gone).unwrap();
        with_crow["holder"].as_array_mut().unwrap().push(json!({ "id": "crow", "ref": "item:crow", "spot": "spot_centre" }));
        let base2 = rows(vec![doc(with_crow)]);
        let moved = resolve_with(&row(json!({})), &base2, &then).unwrap();
        let at = |id: &str| vec!["holder".to_string(), id.to_string()];
        assert_eq!((fate(&moved, &at("pope")), fate(&moved, &at("crow"))), (Some(Fate::Waiting), Some(Fate::Waiting)));
        assert!(answer_change(&mut w, &moved, &at("pope"), ReviewAnswer::Take).unwrap_err().contains("dropped"));
        assert!(answer_change(&mut w, &moved, &at("crow"), ReviewAnswer::Keep).unwrap_err().contains("added"));
        assert_eq!(w.overwrites.len(), 1);
        // a removal kept is held back whole: the pope stays, an overwrite of the entity as it was – marked, as the
        // entity left the base (the mark's own answers stand beside the review's)
        let mut w2 = row(json!({}));
        answer_change(&mut w2, &moved, &at("pope"), ReviewAnswer::Keep).unwrap();
        let r = resolve_with(&w2, &base2, &then).unwrap();
        assert_eq!((spots(&r.doc)[0], fate(&r, &at("pope")), r.marks.len()), (("pope", "spot_left"), None, 1));
        assert_eq!(r.marks[0].why, Marked::Gone);

        // the review closes: what is not taken is pinned as the row reads it, seen moves up, the scene does not move
        let mut left = row(json!({}));
        assert!(reviewed(&mut left, &moved).unwrap_err().contains("the base added it"), "the crow cannot be pinned");
        let mut w = row(json!({}));
        assert!(reviewed(&mut w, &asked).unwrap());
        assert_eq!(w.based.as_ref().unwrap().seen, Some(5));
        assert_eq!(w.overwrites.len(), 3, "spot, stage name and distance pinned as read");
        let r = resolve(&w);
        assert!((r.review.is_empty() && r.marks.is_empty()), "the review is empty, nothing marked");
        assert_eq!(r.doc, asked.doc, "the scene stands as it was read");
        // a scene based on none has no review to close
        let mut alone = blocking(Some("spot_left"), 6.1, "Nave");
        let shown = super::resolve(&alone, &|_| None).unwrap();
        assert!(!reviewed(&mut alone, &shown).unwrap());
    }

    fn assert_unchanged(d: &SceneDocument) {
        let r = resolve(d, &|_| None).unwrap();
        assert_eq!((&r.doc, r.marks.len()), (d, 0), "{}", d.id);
        let text = d.to_json().unwrap();
        assert!(!text.contains("\"based\"") && !text.contains("\"overwrite\""), "{}", d.id);
    }

    /// the scenes stored today name no base: each resolves to itself, and nothing new is written
    #[test]
    fn todays_scenes_resolve_to_themselves() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/tests/fixtures/scenes");
        for f in ["nave.json", "cloud-light.json"] {
            assert_unchanged(&SceneDocument::parse_json(&std::fs::read_to_string(format!("{dir}/{f}")).unwrap()).unwrap());
        }
        for n in crate::scene::BUILTIN {
            let scene = crate::scene::Scene::parse(crate::scene::builtin(n).unwrap()).unwrap();
            assert_unchanged(&SceneDocument::from_scene(n, vec!["catpope".into()], &scene));
        }
    }

    /// Every stored version of every scene in the production seed (`server/db/prod-seed.sql`, not in git; `SCUTOONS_SEED`
    /// names another copy) reads and resolves as before: `cargo test -p deck-space stored_scenes -- --ignored`
    #[test]
    #[ignore = "needs the production seed"]
    fn stored_scenes_load_unchanged() {
        let path = std::env::var("SCUTOONS_SEED").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../server/db/prod-seed.sql").into());
        let seed = std::fs::read_to_string(&path).expect("the production seed");
        let mut scenes = std::collections::BTreeSet::new();
        let mut versions = 0;
        for row in seed.split("\n(").filter(|r| r.contains("'scene:") && r.contains("'scene', ")) {
            let start = row.find("'{").expect("a row's JSON") + 1;
            let mut json = String::new();
            let mut chars = row[start..].chars();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => match chars.next() {
                        Some('n') => json.push('\n'),
                        Some('r') => json.push('\r'),
                        Some('t') => json.push('\t'),
                        Some(o) => json.push(o),
                        None => break,
                    },
                    '\'' => break,
                    c => json.push(c),
                }
            }
            let d = SceneDocument::parse_json(&json).unwrap_or_else(|e| panic!("{e:#}\n{json}"));
            assert_unchanged(&d);
            println!("{} v{}: {} problems, as before", d.id, d.version.map_or("-".into(), |v| v.to_string()), d.check().len());
            scenes.insert(d.id.clone());
            versions += 1;
        }
        println!("{} scenes, {versions} stored versions: unchanged", scenes.len());
        assert!(versions > 0);
    }
}
