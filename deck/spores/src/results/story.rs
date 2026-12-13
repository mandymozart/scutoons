//! A story slot's canvas results (#1114): the same results document a rig keeps per level in `rig.spore_results`
//! (rig.rs), stored on the chapter (`StoryChapter.spore_results`) under `<scene>/<representation>`,
//! or `<scene>/<representation>/slices/<index>/image` for a webtoon slice's picture, or `<scene>/shots/<shot>/asset`
//! for a story shot's picture (#1184: the shot's `asset`, the same slot as every other).
//! The chapter draft is the truth: the story editor's one draft mechanism carries it like every chapter edit, so a
//! collaborator's pick lands with the usual save and reload. A weave is never stored – the canvas is projected from
//! the document and the results are laid over it (projection.rs). The authored spores and wires come from the
//! canvas the representation's `ref` names (`generator:<id>`): a stored canvas document in the chapter's
//! `canvases` map (`crate::authoring`, TRANSFORMS §6a) first, then the shipped canvases authored in code
//! (`crate::builtin`, TRANSFORMS §6).
use deck_space::rig::content::Pin;
use deck_space::story::{Based, Version};
use std::collections::{HashSet, VecDeque};

use protocol::canvas_events;
use protocol::event_rules;
use protocol::spore_network as sp;
use protocol::spore_network::{End, Level, Point, Scope, Weave};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::pick::{PickSpore, Rule};
use super::{edit::Command, Finish, LoopPhase, Results, RunSpec, Take, TrailEntry};
use crate::authoring::{self, Use};
use crate::builtin;
use crate::inputs;
use crate::wildcard;
use deck_space::variables;

pub mod by_hand;
mod delivery;
pub use delivery::{advance_loops, loops_due, LOOP_TURN_INTERVAL};
pub(super) use delivery::Deferred;
use delivery::deliver;
/// canvas events between decks (#1194)
pub mod far;
/// the driver's seam over the MCP (#1186)
pub mod driver;
/// a master opened from the Library with no slot (#1176)
pub mod master;
/// an instance's pin on its master's version (#1179)
pub mod pinned;
/// what the slot's canvas is, and New master (#1180)
pub mod tab;
/// a new slot starts as an instance of its bundle's master (#1179)
pub mod start;
/// the Library's canvases by bundle (#1179)
pub mod shelf;
/// the chain from the blocking: a shot through its camera, the built-in Frame
pub mod frame;
pub mod render;
/// the run gate of the condition spores (#1199)
mod condition;
/// the loop warning: the same walk of who listens to whom, with no spore run (#1197)
pub mod loops;

use pinned::{held, master, master_of};

/// The slot's level inside the chapter: `<scene>/<representation>` names the one canvas of that slot – the results
/// map's key and the projected weave's context alike.
pub fn level(scene: &str, representation: &str) -> String {
    format!("{scene}/{representation}")
}

fn chapter_toons(chapter: &str) -> Option<Vec<String>> {
    let (toon, _) = chapter.strip_prefix("chapter:")?.split_once(':')?;
    Some(vec![toon.into()])
}

/// The chapter document that stores a slot's canvas use: its results, overwrites and pins.
fn home(chapter: &str) -> sp::Home {
    sp::Home { doc: chapter.into(), path: String::new() }
}

/// Who owns the slot's results: `story:<chapter address>/<level>` – as `rig:<subject>/<level>` does on a rig, so a
/// results document can never land on a different canvas use.
fn owner(chapter: &str, level: &str) -> String {
    format!("story:{chapter}/{level}")
}

fn read(doc: &Value, chapter: &str, level: &str) -> Result<Option<Results>, String> {
    let Some(text) = doc
        .get("spore_results")
        .and_then(|map| map.get(level))
        .and_then(Value::as_str)
    else {
        return Ok(None);
    };
    let results: Results = serde_json::from_str(text).map_err(|why| why.to_string())?;
    if results.owner() != owner(chapter, level) {
        return Err("The results belong to a different canvas use.".into());
    }
    Ok(Some(results))
}

/// The results document the slot's canvas holds, if any.
pub fn results(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<Results>, String> {
    read(doc, chapter, &level(scene, representation))
}

/// `shots/<shot>/asset` → the story shot's id: the slot of a shot's picture (#1184); `None` on any other slot.
pub(crate) fn shot_slot(representation: &str) -> Option<&str> {
    representation.strip_prefix("shots/")?.strip_suffix("/asset").filter(|id| !id.is_empty() && !id.contains('/'))
}

/// The story shot a slot stands on (#1114): a shot's picture its own shot, a webtoon slice's picture
/// (`<representation>/slices/<i>/image`) the shot the slice lies under (`shot`). The same canvas then frames either
/// through that shot's camera. `None`: a slot for no shot, a slice that names none.
pub fn slot_shot(doc: &Value, scene: &str, representation: &str) -> Option<String> {
    if let Some(shot) = shot_slot(representation) {
        return Some(shot.to_string());
    }
    let (_, path) = representation.split_once("/slices/")?;
    let index = path.strip_suffix("/image")?.parse::<usize>().ok()?;
    let rep = rep_of(doc, scene, representation)?;
    if rep.get("kind").and_then(Value::as_str) != Some("webtoon") {
        return None;
    }
    rep.get("slices")?.as_array()?.get(index)?.get("shot")?.as_str().filter(|shot| !shot.is_empty()).map(str::to_string)
}

/// The value a slot's path stands on: a representation (a slice's parent), or a story shot for `shots/<id>/asset`.
fn rep_of<'a>(doc: &'a Value, scene: &str, id: &str) -> Option<&'a Value> {
    let (list, id) = match shot_slot(id) {
        Some(shot) => ("shots", shot),
        None => ("representations", id.split_once("/slices/").map_or(id, |(rep, _)| rep)),
    };
    doc.get("scenes")?
        .as_array()?
        .iter()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(scene))?
        .get(list)?
        .as_array()?
        .iter()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(id))
}

/// The slot's canvas: a representation's `ref`, or its inline webtoon picture's `image` for
/// `<representation>/slices/<zero-based index>/image`. Plain files show an empty level.
/// Slice results stay in the chapter's `spore_results`, not a separate webtoon draft.
pub fn canvas<'a>(doc: &'a Value, scene: &str, representation: &str) -> Option<&'a str> {
    let rep = rep_of(doc, scene, representation)?;
    let reference = if shot_slot(representation).is_some() {
        rep.get("asset")?
    } else if let Some((_, path)) = representation.split_once("/slices/") {
        let index = path.strip_suffix("/image")?.parse::<usize>().ok()?;
        if rep.get("kind")?.as_str()? != "webtoon" {
            return None;
        }
        rep.get("slices")?.as_array()?.get(index)?.get("image")?
    } else {
        rep.get("ref")?
    };
    reference.as_str().filter(|r| r.starts_with("generator:"))
}

/// What a slot shows where the stage or a picture reads it (rule 11: the pick points at the version the slot holds): a
/// canvas slot its picked version's result (`scene:<id>@<n>`), any other slot the address it names. `None`: a canvas
/// slot with nothing picked yet, or no such slot.
pub fn shown(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Option<String>, String> {
    if canvas(doc, scene, representation).is_none() {
        return Ok(rep_of(doc, scene, representation).and_then(|rep| rep.get("ref")).and_then(Value::as_str).map(str::to_string));
    }
    let results = read(doc, chapter, &level(scene, representation))?;
    Ok(results.as_ref().and_then(Results::picked).and_then(|item| item.take.artifact()).map(|artifact| artifact.work.clone()))
}

fn rep_mut<'a>(doc: &'a mut Value, scene: &str, id: &str) -> Option<&'a mut Value> {
    rep_of_mut(doc, scene, id)
}

/// The representation `based.on` names, looked up as the canvas's source spore: by its id in the slot's own scene,
/// or by the leaf of its address (`chapter:<n>.<id>`) in any scene of the chapter.
fn base(doc: &Value, scene: &str, representation: &str) -> Option<builtin::Base> {
    let on = rep_of(doc, scene, representation)?
        .get("based")?
        .get("on")?
        .as_str()?;
    let id = on.rsplit('.').next().unwrap_or(on);
    let base = rep_of(doc, scene, id).or_else(|| {
        doc.get("scenes")?
            .as_array()?
            .iter()
            .flat_map(|s| {
                s.get("representations")
                    .and_then(|r| r.as_array().map(|a| a.iter()))
                    .into_iter()
                    .flatten()
            })
            .find(|r| r.get("id").and_then(Value::as_str) == Some(id))
    })?;
    Some(builtin::Base {
        label: base.get("id")?.as_str()?.into(),
        address: base
            .get("ref")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .into(),
        kind: base.get("kind")?.as_str()?.into(),
    })
}

/// The slot's base for the mark (TRANSFORMS §5): the representation `based.on` names – its id, its
/// address (`ref`) and its kind, as the canvas's source spore draws it.
pub fn base_of(doc: &Value, scene: &str, representation: &str) -> Option<builtin::Base> {
    base(doc, scene, representation)
}

/// What the slot's mark says (#1154, TRANSFORMS §5): `base` is the address `based.on` names, `seen`
/// the base's version the result is reviewed up to (Keep moves it), `made_from` the base's version
/// the run used – a fact of the run that never changes – `waiting` that a newer unpicked version
/// exists (a pick by hand, or a wired pick that has not fired), and `orphaned` that `made_by`
/// names a take the results no longer hold (the pick was cleared or the take deleted): provenance
/// degrades to orphaned – "the made version is gone" – and stays on the slot.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub base: Option<String>,
    pub seen: Option<u32>,
    pub made_from: Option<u32>,
    pub waiting: bool,
    pub orphaned: bool,
}

/// The slot's review position: the picked result's `based` and whether a newer version waits.
/// `None` = the slot has neither a `based` nor results – the mark has nothing to say.
pub fn review(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<Review>, String> {
    let based: Option<Based> = rep_of(doc, scene, representation)
        .and_then(|r| r.get("based"))
        .cloned()
        .map(|b| serde_json::from_value(b).map_err(|why| why.to_string()))
        .transpose()?;
    let results = read(doc, chapter, &level(scene, representation))?;
    let waiting = results.as_ref().is_some_and(Results::waiting_review);
    let orphaned = based
        .as_ref()
        .and_then(|b| b.made_by.as_ref())
        .is_some_and(|made_by| {
            !results.as_ref().is_some_and(|results| {
                results.items().iter().any(|item| {
                    item.id.run == made_by.run && item.id.take == made_by.take
                })
            })
        });
    if based.is_none() && !waiting {
        return Ok(None);
    }
    Ok(Some(Review {
        base: based.as_ref().map(|b| b.on.clone()),
        seen: based.as_ref().and_then(|b| b.seen),
        made_from: based
            .as_ref()
            .and_then(|b| b.made_by.as_ref())
            .map(|made_by| made_by.from),
        waiting,
        orphaned,
    }))
}

/// Keep (#1154, TRANSFORMS §7a): the slot's `based.seen` moves up to the base's current version –
/// `keep_made` leaves the review alone when `current` is not past it and `made_by.from` never
/// moves. `true` = the document changed and a save should follow.
pub fn keep(
    doc: &mut Value,
    scene: &str,
    representation: &str,
    current: Version,
) -> Result<bool, String> {
    let Some(rep) = rep_mut(doc, scene, representation) else {
        return Err("The slot is no representation of this scene.".into());
    };
    let Some(stored) = rep.get("based") else {
        return Ok(false);
    };
    let mut based: Based =
        serde_json::from_value(stored.clone()).map_err(|why| why.to_string())?;
    let before = based.seen;
    based.keep_made(current);
    if based.seen == before {
        return Ok(false);
    }
    rep["based"] = serde_json::to_value(&based).map_err(|why| why.to_string())?;
    Ok(true)
}

/// The picked result's provenance into the slot's `based` (#1154, TRANSFORMS §4): `made_by` records
/// the canvas's `generator:<id>` address, its version, the run and the take, `from` the base's
/// version the run used; `seen` restarts the review at that version. A slot without `based` keeps
/// none – the record needs the base it names.
fn record_based(
    doc: &mut Value,
    scene: &str,
    representation: &str,
    results: &Results,
) -> Result<(), String> {
    let Some(rep) = rep_mut(doc, scene, representation) else {
        return Ok(());
    };
    let Some(stored) = rep.get("based") else {
        return Ok(());
    };
    let mut based: Based =
        serde_json::from_value(stored.clone()).map_err(|why| why.to_string())?;
    if !results.update_based(&mut based) {
        return Ok(());
    }
    rep["based"] = serde_json::to_value(&based).map_err(|why| why.to_string())?;
    Ok(())
}

/// The base's version the slot's draft last took or reviewed (`based.seen`); the stub's `from` when a run starts.
fn seen(doc: &Value, scene: &str, representation: &str) -> u32 {
    rep_of(doc, scene, representation)
        .and_then(|r| r.get("based"))
        .and_then(|b| b.get("seen"))
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .unwrap_or(0)
}

/// What the slot's use lays over `canvas` (MASTERS.md rule 7): its overwrites and additions; nothing when it lays
/// nothing, or lays it over another canvas. Read by the level alone, as the own values are; a results document filed
/// under another use is refused.
fn use_over(doc: &Value, level: &str, canvas: &str) -> Result<authoring::Over, String> {
    let Some(text) = doc.get("spore_results").and_then(|map| map.get(level)).and_then(Value::as_str) else {
        return Ok(Default::default());
    };
    let results: Results = serde_json::from_str(text).map_err(|why| why.to_string())?;
    if !results.owner().ends_with(&format!("/{level}")) {
        return Err("The results belong to a different canvas use.".into());
    }
    Ok(results.over(canvas))
}

/// The slot's canvas as its use reads it: the master the slot's `ref` names – at its pin, stored or shipped – with
/// what the use lays over it. `None` when the `ref` names no canvas.
pub fn use_canvas(doc: &Value, scene: &str, representation: &str) -> Result<Option<authoring::CanvasDoc>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(None);
    };
    let Some(master) = master(doc, scene, representation)? else {
        return Ok(None);
    };
    let own = use_over(doc, &level(scene, representation), canvas)?;
    authoring::overlaid(&master, &own).map(Some)
}

/// The slot's authored canvas only: the spores and threads of the canvas its `ref` names, no results laid over.
/// A stored canvas document (`canvases`) authors from itself; anything else asks the shipped canvases.
/// Its wildcards (#1176) are resolved from this slot (`wildcard::resolve_weave`): the stored canvas keeps them.
fn authored(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    canvas: &str,
    label: &str,
) -> Result<Weave, String> {
    let mut weave = Weave {
        scope: Scope::Story,
        toons: chapter_toons(chapter),
        context: level(scene, representation),
        levels: vec![Level {
            address: level(scene, representation),
            label: label.into(),
        }],
        spores: Vec::new(),
        threads: Vec::new(),
        stubs: Vec::new(),
        problems: Vec::new(),
        canvas: None,
        home: Some(home(chapter)),
    };
    let base = base(doc, scene, representation);
    // a shot's picture and a slice's are stills; a representation's slot holds what its kind says
    let kind = match start::takes(doc, scene, representation) {
        Some("still") => Some("still"),
        _ => rep_of(doc, scene, representation).and_then(|rep| rep.get("kind")).and_then(Value::as_str),
    };
    let requires = crate::startup::slot(base.as_ref(), label, kind.unwrap_or_default());
    let own = use_over(doc, &level(scene, representation), canvas)?;
    match held(doc, scene, representation)? {
        Some(stored) => authoring::author(&mut weave, &authoring::overlaid(&stored, &own)?, &requires),
        None if own.is_empty() => builtin::author(&mut weave, canvas, &requires),
        None => {
            let shipped = authoring::resolve(doc, canvas, base.as_ref(), label)?;
            authoring::author(&mut weave, &authoring::overlaid(&shipped, &own)?, &requires)
        }
    }
    let here = wildcard::Context::slot(chapter, scene, representation);
    wildcard::resolve_weave(&mut weave, doc, Some(&here));
    Ok(weave)
}

/// The slot's one canvas: the authored level of the `story` scope (the canvas the representation's `ref` names –
/// the shipped Render canvas `generator:render`, `crate::builtin`) with the pick card and the slot's version items
/// projected over it. `chapter` is the chapter's address (`chapter:<toon>:<n>`), `label` what the breadcrumb shows
/// for the level.
pub fn project(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    label: &str,
) -> Result<Weave, String> {
    let level = level(scene, representation);
    let mut weave = match canvas(doc, scene, representation) {
        Some(canvas) => authored(doc, chapter, scene, representation, canvas, label)?,
        None => Weave {
            scope: Scope::Story,
            toons: chapter_toons(chapter),
            context: level.clone(),
            levels: vec![Level {
                address: level,
                label: label.into(),
            }],
            spores: Vec::new(),
            threads: Vec::new(),
            stubs: Vec::new(),
            problems: Vec::new(),
            canvas: None,
            home: Some(home(chapter)),
        },
    };
    if let Some(results) = read(doc, chapter, &weave.context)? {
        results.project_picker(&mut weave)?;
        results.project(&mut weave)?;
    }
    let local = format!("story:{chapter}/");
    for spore in &mut weave.spores {
        if crate::menu::is_outside_event(spore) {
            let on = listener_on(doc, chapter, scene, representation, spore)?;
            let near = spore.address.starts_with(&local) || far::reachable(&spore.address);
            let word = if on { "Listener on" } else { "Listener off" };
            spore.detail = Some(if near { word.into() } else { format!("{word} \u{2014} {}", crate::menu::UNREACHABLE) });
        }
    }
    Ok(weave)
}

/// The base's change (§4, the wired rerun): the event `changed` publishes, heard by `event:changed`.
pub(crate) const CHANGED: &str = "changed";

/// An event name as its Here start spore's kind (`canvas.failed` → `event:canvas:failed`,
/// `changed` → `event:changed`).
pub(crate) fn event_kind(name: &str) -> String {
    format!("event:{}", name.replacen('.', ":", 1))
}

/// The address an `event:address` spore stores for a canvas use's event (#1151): the publishing
/// use's owner and the event, `story:<chapter>/<scene>/<representation>#canvas.failed` – one grammar
/// for every scope, so a far scope (u4) names another chapter's use the same way.
pub fn listen_address(chapter: &str, scene: &str, representation: &str, event: &str) -> String {
    format!("{}#{event}", owner(chapter, &level(scene, representation)))
}

/// The slot a canvas use's run and delivery belong to: the chapter address and the scene and
/// representation naming the level. `from` is the base's version a run here is made from when the
/// caller knows it (a change delivery); else the run takes `based.seen`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Slot {
    chapter: String,
    scene: String,
    representation: String,
    from: Option<u32>,
}

impl Slot {
    fn new(chapter: &str, scene: &str, representation: &str) -> Self {
        Self {
            chapter: chapter.into(),
            scene: scene.into(),
            representation: representation.into(),
            from: None,
        }
    }

    fn level(&self) -> String {
        level(&self.scene, &self.representation)
    }
}

type StoryTrail = event_rules::Trail<TrailEntry>;

/// One event published on the chapter: the use that published it, its name and the trail of
/// slot-qualified wire ends its chain already fired.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Published {
    by: Slot,
    name: String,
    trail: StoryTrail,
}

/// Every canvas use of the chapter, including inline webtoon slice pictures.
fn slots(doc: &Value) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for scene in doc.get("scenes").and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = scene.get("id").and_then(Value::as_str) else { continue };
        for rep in scene.get("representations").and_then(Value::as_array).into_iter().flatten() {
            let Some(rep_id) = rep.get("id").and_then(Value::as_str) else { continue };
            if canvas(doc, id, rep_id).is_some() { found.push((id.into(), rep_id.into())); }
            if rep.get("kind").and_then(Value::as_str) == Some("webtoon") {
                for index in 0..rep.get("slices").and_then(Value::as_array).map_or(0, Vec::len) {
                    let path = format!("{rep_id}/slices/{index}/image");
                    if canvas(doc, id, &path).is_some() { found.push((id.into(), path)); }
                }
            }
        }
        for shot in scene.get("shots").and_then(Value::as_array).into_iter().flatten() {
            let Some(shot_id) = shot.get("id").and_then(Value::as_str) else { continue };
            let path = format!("shots/{shot_id}/asset");
            if canvas(doc, id, &path).is_some() { found.push((id.into(), path)); }
        }
    }
    found
}

/// The Chapter scope of the add menu (#1151, TRANSFORMS §7): every canvas use of the chapter and its
/// own events, each an `event:address` candidate with the listened address stored
/// (`builtin::address_candidate`).
pub(crate) fn chapter_events(doc: &Value, chapter: &str) -> Vec<protocol::spore_checks::Candidate> {
    slots(doc)
        .into_iter()
        .flat_map(|(s, r)| {
            canvas_events::ALL.map(|name| {
                builtin::address_candidate(
                    &listen_address(chapter, &s, &r, name),
                    &format!("{s}/{r} \u{2014} {name}"),
                )
            })
        })
        .collect()
}

/// A printed target's events (#1140, XR step 7): what a target in a scene of the chapter publishes when
/// the phone's tracker – or the editor's found-by-hand – finds, loses or taps it
/// (`deck_space::scene_targets::TargetEventKind`). Offered in the Chapter scope beside the canvases' own.
pub use deck_space::scene_targets::TARGET_EVENTS;

/// A target event's name (`TargetEventKind::Found` → `target.found`).
pub fn target_event(kind: deck_space::scene_targets::TargetEventKind) -> &'static str {
    kind.event_name()
}

/// The address an `event:address` spore stores for a target's event (#1140): the target as a part of
/// the chapter's scene representation that shows it – `<representation>/targets/<target>`, as a webtoon
/// slice's picture is `<representation>/slices/<index>/image` – and the event, through the one grammar
/// of `listen_address`: `story:<chapter>/<scene>/<representation>/targets/<target>#target.found`.
pub fn target_address(chapter: &str, scene: &str, representation: &str, target: &str, event: &str) -> String {
    listen_address(chapter, scene, &format!("{representation}/targets/{target}"), event)
}

/// The chapter's scene representations that show deck scene `id` (`ref: scene:<id>`): where its
/// targets' events are addressed.
fn scene_uses(doc: &Value, id: Option<&str>) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    for scene in doc.get("scenes").and_then(Value::as_array).into_iter().flatten() {
        let Some(scene_id) = scene.get("id").and_then(Value::as_str) else { continue };
        for rep in scene.get("representations").and_then(Value::as_array).into_iter().flatten() {
            let Some(rep_id) = rep.get("id").and_then(Value::as_str) else { continue };
            let Some(shown) = rep.get("ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("scene:")) else { continue };
            if rep.get("kind").and_then(Value::as_str) == Some("scene") && id.is_none_or(|id| id == shown) {
                found.push((scene_id.into(), rep_id.into(), shown.into()));
            }
        }
    }
    found
}

/// The deck scenes a chapter shows (`ref: scene:<id>` on a scene representation), each once, in the chapter's order:
/// where a host that is no chapter canvas (a rig, a show row) finds the scenes whose targets it offers (#1212).
pub fn shown_scenes(doc: &Value) -> Vec<String> {
    let mut shown: Vec<String> = Vec::new();
    for (_, _, scene) in scene_uses(doc, None) {
        if !shown.contains(&scene) {
            shown.push(scene);
        }
    }
    shown
}

/// The enabled targets of a deck scene document, in authored order – what `target_events` offers for it.
pub fn scene_targets(scene: &deck_space::scene_document::SceneDocument) -> Vec<String> {
    use deck_space::scene_parts::PartContent;
    scene
        .parts
        .iter()
        .filter(|part| matches!(part.content, PartContent::Target { enabled: true, .. }))
        .map(|part| part.id.clone())
        .collect()
}

/// The targets' events of the Chapter scope (#1140, TRANSFORMS §7): for every scene representation of
/// the chapter (`ref: scene:<id>`), the enabled targets `targets_of` names for its deck scene – the
/// host's held scene drafts, `scene_targets` – each with its found, lost and tap as an `event:address`
/// candidate (`builtin::address_candidate`, `target_address`).
pub(crate) fn target_events(
    doc: &Value,
    chapter: &str,
    targets_of: impl Fn(&str) -> Vec<String>,
) -> Vec<protocol::spore_checks::Candidate> {
    let mut found = Vec::new();
    for (scene, representation, shown) in scene_uses(doc, None) {
        for target in targets_of(&shown) {
            for name in TARGET_EVENTS {
                found.push(builtin::address_candidate(
                    &target_address(chapter, &scene, &representation, &target, name),
                    &format!("{scene}/{representation} \u{2014} {target} \u{2014} {name}"),
                ));
            }
        }
    }
    found
}

/// A target's found, lost or tap heard (#1140, XR step 7): every enabled `event:address` listener of
/// the chapter whose stored address names the target's event on a scene representation showing the
/// event's scene (`target_address`) fires its wires as a delivered canvas event does (`fire_targets`), and
/// what those firings produce is delivered on (`deliver`, hop-capped). The event comes from
/// `deck_space::scene_play::Playing::target` – the tracker's or the found-by-hand's `Tracking::apply`.
/// `true` = a listener fired and the document changed: a save should follow.
pub fn hear_target(
    doc: &mut Value,
    chapter: &str,
    event: &deck_space::scene_targets::TargetEvent,
) -> Result<bool, String> {
    let name = target_event(event.kind);
    let mut listeners = Vec::new();
    for (scene, representation, _) in scene_uses(doc, Some(&event.scene)) {
        let address = target_address(chapter, &scene, &representation, &event.target, name);
        listeners.extend(addressed(doc, chapter, &address, None, false)?);
    }
    if listeners.is_empty() {
        return Ok(false);
    }
    let produced = fire_targets(doc, listeners, &StoryTrail::new())?;
    deliver(doc, produced)?;
    Ok(true)
}

/// A canvas event spore's play on the slot's canvas (#1114): the thread the fired end starts names the
/// target – a pick's "Pick now" inlet takes the pick event, any other inlet starts the producer's run –
/// and the canvas's own events the run produces are delivered to their listeners in the chapter
/// (`deliver`). `near` is the producer's bottom-left in canvas rems, as the canvas last measured it.
pub fn run(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    fire: &End,
    near: Point,
) -> Result<bool, String> {
    run_for(doc, chapter, scene, representation, fire, near, None)
}

/// `run`, for one shot of the slot's story scene ("By hand" on the shot picked on the timeline, #1182) or for all of
/// them in order (`None`). A run for one shot writes only that shot and takes the rest from the picked version
/// (MASTERS.md rule 11); what `part_problem` says refuses it before anything changes. The events it delivers run whole.
pub fn run_for(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    fire: &End,
    near: Point,
    shot: Option<&str>,
) -> Result<bool, String> {
    if let Some(shot) = shot {
        if let Some(problem) = part_problem(doc, chapter, scene, representation, shot)? {
            return Err(problem);
        }
    }
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Err("The slot has no canvas to run.".into());
    };
    let weave = authored(doc, chapter, scene, representation, &canvas, representation)?;
    let slot = Slot::new(chapter, scene, representation);
    // a broken condition on the way refuses the run before it starts; one that does not hold keeps its ends unreached
    let gate = condition::gate(doc, &slot, &weave, fire, shot)?;
    if !gate.refusals.is_empty() {
        return Err(gate.refusals.join(" "));
    }
    record_conditions(doc, &slot, &gate.met)?;
    let ends = gate.ends;
    let trail = first_trail(&slot, &ends, &gate.via);
    restart_loops(doc, &slot, &gate.via)?;
    for stop in &gate.stops {
        record_stop(doc, &slot, &stop.end, stop.sentence.clone())?;
        end_loops(doc, &slot, &stop.through)?;
    }
    if ends.is_empty() {
        return if gate.stops.is_empty() { Err("The event starts nothing on this canvas.".to_string()) } else { Ok(false) };
    }
    let firing = Firing { slot: &slot, canvas: &canvas, weave: &weave, trail: &trail };
    let produced = fire_many(doc, firing, &ends, near, shot)?;
    deliver(doc, published(&slot, produced, &trail)).map(|_| true)
}

/// Why the slot cannot run for `shot` alone (MASTERS.md rule 11, qualifier 1) – `None` = it can: the shot is one of the
/// slot's story scene, the canvas's output is made of parts (a file – a video, a picture, a song – is always made
/// whole) and a version with an artifact is picked to take the other shots from. An error when the slot has no canvas.
pub fn part_problem(doc: &Value, chapter: &str, scene: &str, representation: &str, shot: &str) -> Result<Option<String>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Err("The slot has no canvas to run.".into());
    };
    if let Some(problem) = deck_space::masters::part_run_problem(output_of(&master_of(doc, scene, representation, canvas)?).as_deref()) {
        return Ok(Some(problem));
    }
    if !shots(doc, scene).iter().any(|s| s == shot) {
        return Ok(Some(format!("{shot} is no shot of this story scene.")));
    }
    let rest = read(doc, chapter, &level(scene, representation))?.and_then(|results| results.rest());
    Ok(rest.is_none().then(|| "Nothing is picked yet to take the other shots from: run all shots first.".to_string()))
}

/// What one slot's firing produced, as events published by it with the trail that caused them.
fn published(by: &Slot, names: Vec<&'static str>, trail: &StoryTrail) -> Vec<Published> {
    names
        .into_iter()
        .map(|name| Published { by: by.clone(), name: name.into(), trail: trail.clone() })
        .collect()
}

/// A later arrival of the use's failed run, as the host delivers one when a generation ends (tests of #1198).
#[cfg(test)]
pub(super) fn hear_failed(doc: &mut Value, chapter: &str, scene: &str, representation: &str) -> Result<(), String> {
    let by = Slot::new(chapter, scene, representation);
    deliver(doc, published(&by, vec![canvas_events::FAILED], &StoryTrail::new()))
}

fn trail_entry(slot: &Slot, end: &End) -> TrailEntry {
    TrailEntry {
        slot: owner(&slot.chapter, &slot.level()),
        end: end.clone(),
    }
}

/// `trail` plus every end this firing is allowed to fire, duplicate ends once.
fn trail_with(slot: &Slot, mut trail: StoryTrail, ends: &[End]) -> StoryTrail {
    for end in ends {
        let entry = trail_entry(slot, end);
        if !trail.fires(&entry) {
            trail.push(entry);
        }
    }
    trail
}

/// The first play's ends seed the chain's trail, so a listener wiring back to one of them is a loop.
/// A play through a loop spore (#1198, `via`) is that loop's first round.
fn first_trail(slot: &Slot, ends: &[End], via: &[(End, Vec<String>)]) -> StoryTrail {
    let mut trail = trail_with(slot, StoryTrail::new(), ends);
    count_rounds(slot, &mut trail, via.iter().flat_map(|(_, ids)| ids.iter().map(String::as_str)));
    trail
}

/// A play by hand through a loop spore (#1198) starts every loop on its path afresh: round one, running,
/// whatever stopped it before.
fn restart_loops(doc: &mut Value, slot: &Slot, via: &[(End, Vec<String>)]) -> Result<(), String> {
    let mut ids: Vec<&str> = Vec::new();
    for id in via.iter().flat_map(|(_, ids)| ids.iter().map(String::as_str)) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Ok(());
    }
    let level = slot.level();
    let mut results = read(doc, &slot.chapter, &level)?.unwrap_or_else(|| Results::new(owner(&slot.chapter, &level)));
    results.deferred_events.retain(|event| !event.passes_any(&ids));
    for id in ids {
        results.set_loop(id, 1, LoopPhase::Running);
    }
    store(doc, &level, &results)
}

fn note_loop(doc: &mut Value, slot: &Slot, id: &str, round: u32, phase: LoopPhase) -> Result<(), String> {
    let level = slot.level();
    let mut results = read(doc, &slot.chapter, &level)?.unwrap_or_else(|| Results::new(owner(&slot.chapter, &level)));
    results.set_loop(id, round, phase);
    store(doc, &level, &results)
}

fn loop_phase(doc: &Value, slot: &Slot, id: &str) -> Result<Option<LoopPhase>, String> {
    Ok(read(doc, &slot.chapter, &slot.level())?.and_then(|results| results.loop_run(id).map(|run| run.phase)))
}

/// Stop a loop spore by hand (#1198, the Stop control): the next delivery through it is kept out with a sentence on
/// its end, and it shows stopped until a play by hand starts it again. `false` = the use has no such loop running.
pub fn stop_loop(doc: &mut Value, chapter: &str, scene: &str, representation: &str, id: &str) -> Result<bool, String> {
    let slot = Slot::new(chapter, scene, representation);
    let Some(run) = read(doc, chapter, &slot.level())?.and_then(|results| results.loop_run(id).cloned()) else {
        return Ok(false);
    };
    if run.phase != LoopPhase::Running {
        return Ok(false);
    }
    note_loop(doc, &slot, id, run.round, LoopPhase::Stopped)?;
    Ok(true)
}

/// A condition kept an event from an end on `slot`: the running loops on the event's exact path to it end
/// there (#1198 unit 4), not every loop the canvas holds.
fn end_loops(doc: &mut Value, slot: &Slot, through: &[String]) -> Result<(), String> {
    if through.is_empty() {
        return Ok(());
    }
    let level = slot.level();
    let Some(mut results) = read(doc, &slot.chapter, &level)? else { return Ok(()) };
    let ended: Vec<(String, u32)> = through
        .iter()
        .filter_map(|id| {
            let run = results.loop_run(id)?;
            (run.phase == LoopPhase::Running).then(|| (id.clone(), run.round))
        })
        .collect();
    for (id, round) in &ended {
        results.set_loop(id, *round, LoopPhase::Done);
    }
    if !ended.is_empty() {
        store(doc, &level, &results)?;
    }
    Ok(())
}

/// The rounds a loop spore sets (#1198): `None` = without an end.
fn loop_limit(weave: &Weave, id: &str) -> Option<u32> {
    let spore = weave.spores.iter().find(|spore| spore.id == id)?;
    event_rules::loop_rounds(crate::builtin::loop_text(spore)?)
}

/// The loop on `through` that keeps this delivery out: stopped by hand, past its rounds, or, until the
/// clearance and budget exist (#1147), one whose chain holds a paid spore — refused, never cleared per
/// round (#1198 unit 4). `None`: every loop on the path passes and the end stays fresh.
fn loop_stop(
    doc: &mut Value,
    slot: &Slot,
    weave: &Weave,
    source_trail: &StoryTrail,
    through: &[String],
) -> Result<Option<String>, String> {
    for id in through {
        if loop_phase(doc, slot, id)? == Some(LoopPhase::Stopped) {
            return Ok(Some(event_rules::loop_stopped_sentence(id)));
        }
        if let Some(paid) = crate::builtin::paid_in_loop(weave, id) {
            let label = if paid.label.trim().is_empty() { paid.id.clone() } else { paid.label.clone() };
            return Ok(Some(event_rules::paid_loop_sentence(id, &label)));
        }
        let rounds = loop_limit(weave, id);
        if rounds.is_some_and(|rounds| source_trail.rounds(&loop_key(slot, id)) >= rounds) {
            let rounds = rounds.unwrap_or_default();
            note_loop(doc, slot, id, rounds, LoopPhase::Done)?;
            return Ok(Some(event_rules::loop_sentence(id, rounds)));
        }
    }
    Ok(None)
}

fn loop_key(slot: &Slot, id: &str) -> String {
    format!("{}/{id}", owner(&slot.chapter, &slot.level()))
}

/// One more round through each distinct loop of `ids`, on `trail`.
fn count_rounds<'a>(slot: &Slot, trail: &mut StoryTrail, ids: impl Iterator<Item = &'a str>) {
    let mut counted: Vec<&str> = Vec::new();
    for id in ids {
        if !counted.contains(&id) {
            counted.push(id);
            trail.count_round(&loop_key(slot, id));
        }
    }
}

fn record_stop(doc: &mut Value, slot: &Slot, end: &End, text: String) -> Result<(), String> {
    let level = slot.level();
    let mut results = read(doc, &slot.chapter, &level)?
        .unwrap_or_else(|| Results::new(owner(&slot.chapter, &level)));
    results.stop_event(end, text);
    store(doc, &level, &results)
}

/// What the condition spores the event met decided, kept on the use for the canvas to say.
fn record_conditions(doc: &mut Value, slot: &Slot, met: &[(String, bool)]) -> Result<(), String> {
    if met.is_empty() {
        return Ok(());
    }
    let level = slot.level();
    let mut results = read(doc, &slot.chapter, &level)?.unwrap_or_else(|| Results::new(owner(&slot.chapter, &level)));
    let changed = met.iter().fold(false, |changed, (spore, holds)| results.set_condition(spore, *holds) | changed);
    if changed {
        store(doc, &level, &results)?;
    }
    Ok(())
}

fn clear_stop(doc: &mut Value, slot: &Slot, end: &End) -> Result<(), String> {
    let level = slot.level();
    let Some(mut results) = read(doc, &slot.chapter, &level)? else {
        return Ok(());
    };
    if !results.event_stops().iter().any(|stop| stop.spore == end.spore && stop.port == end.port) {
        return Ok(());
    }
    results.clear_event_stop(end);
    store(doc, &level, &results)
}

/// The producers directly downstream of `producer` in weave order: a spore the weave carries matter
/// or an event to, which has an event inlet of its own. Inputs upstream of the fired spore keep their
/// last result (TRANSFORMS question 25); these are the spores after it, as the weave goes.
fn downstream(weave: &Weave, producer: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    let mut todo: VecDeque<String> = weave
        .threads
        .iter()
        .filter(|thread| thread.from.spore == producer)
        .map(|thread| thread.to.spore.clone())
        .collect();
    while let Some(id) = todo.pop_front() {
        if !seen.insert(id.clone()) {
            continue;
        }
        let Some(spore) = weave.spores.iter().find(|spore| spore.id == id) else { continue };
        let startable = spore.family == sp::Family::Action
            && spore.ports.iter().any(|port| port.dir == sp::Direction::In && port.signal == sp::Signal::Event && port.id != super::pick::EVENT);
        if startable {
            if !found.contains(&id) {
                found.push(id);
            }
            continue;
        }
        todo.extend(
            weave
                .threads
                .iter()
                .filter(|thread| thread.from.spore == id)
                .map(|thread| thread.to.spore.clone()),
        );
    }
    found
}

/// The order the directly fired producers and the producers downstream of them run in: downstream
/// only after the triggered producers feeding it, each once, ties in the weave's discovery order.
/// What lies upstream of the fired producers is not in the order: its last result is taken.
fn run_order(weave: &Weave, roots: &[String]) -> Vec<String> {
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    let mut todo = VecDeque::new();
    for root in roots {
        if seen.insert(root.clone()) {
            order.push(root.clone());
            todo.push_back(root.clone());
        }
    }
    while let Some(producer) = todo.pop_front() {
        for next in downstream(weave, &producer) {
            if seen.insert(next.clone()) {
                order.push(next.clone());
                todo.push_back(next);
            }
        }
    }
    let mut edges = Vec::new();
    for producer in &order {
        for next in downstream(weave, producer) {
            if seen.contains(&next) {
                edges.push((producer.clone(), next));
            }
        }
    }
    let mut ran = HashSet::new();
    let mut ordered = Vec::new();
    for _ in 0..order.len() {
        let mut progressed = false;
        for producer in &order {
            if ran.contains(producer) {
                continue;
            }
            let waiting = edges.iter().any(|(before, after)| after == producer && !ran.contains(before));
            if !waiting {
                ran.insert(producer.clone());
                ordered.push(producer.clone());
                progressed = true;
            }
        }
        if !progressed {
            break;
        }
    }
    ordered
}

/// A pick inlet fired by an event (`fire_many`): `Some` is what the pick produced; `None` means the
/// end names no pick spore and the caller treats it as a producer, as before.
fn fire_pick(
    doc: &mut Value,
    slot: &Slot,
    weave: &Weave,
    to: &End,
) -> Result<Option<Vec<&'static str>>, String> {
    let level = slot.level();
    let mut results = read(doc, &slot.chapter, &level)?
        .unwrap_or_else(|| Results::new(owner(&slot.chapter, &level)));
    let rule = results.policy().rule();
    let Some(picker) = PickSpore::in_weave(weave, &to.spore, rule) else {
        return Ok(None);
    };
    if results.event_pick(&picker).is_some() {
        record_based(doc, &slot.scene, &slot.representation, &results)?;
        store(doc, &level, &results)?;
        return Ok(Some(vec![canvas_events::PICKED]));
    }
    // a pick event that picks nothing ends the delivery here
    Ok(Some(Vec::new()))
}

/// The stop key a clearance refusal keeps on the producer's card (#1247): no port of a spore, so it never meets a wire's.
const CLEARANCE_STOP: &str = "#clearance";

/// The canvas use one event firing runs on, with the trail that caused it.
#[derive(Clone, Copy)]
struct Firing<'a> {
    slot: &'a Slot,
    canvas: &'a str,
    weave: &'a Weave,
    trail: &'a StoryTrail,
}

/// The wire ends one firing reaches: a pick's "Pick now" inlet delivers the pick event; every other
/// inlet starts its producer. The producers wired after those producers then run in `run_order`.
/// The canvas's own events these runs produce come back for the caller's `deliver`.
fn fire_many(
    doc: &mut Value,
    firing: Firing<'_>,
    ends: &[End],
    near: Point,
    shot: Option<&str>,
) -> Result<Vec<&'static str>, String> {
    let Firing { slot, weave, .. } = firing;
    let mut produced = Vec::new();
    let mut roots = Vec::new();
    for to in ends {
        clear_stop(doc, slot, to)?;
        if to.port == super::pick::EVENT {
            if let Some(picked) = fire_pick(doc, slot, weave, to)? {
                produced.extend(picked);
                continue;
            }
        }
        roots.push(to.spore.clone());
    }
    for producer in run_order(weave, &roots) {
        let at = if roots.first() == Some(&producer) {
            near.clone()
        } else {
            weave.canvas.as_ref()
                .and_then(|doc| doc.placed.as_ref())
                .and_then(|placed| placed.get(&producer))
                .cloned()
                .unwrap_or_else(|| near.clone())
        };
        let made = run_once(doc, firing, producer, at, shot)?;
        // a Frame waiting for its still ends the firing: a run after it would take its place
        let waits = made == [canvas_events::STARTED];
        produced.extend(made);
        if waits {
            break;
        }
    }
    Ok(produced)
}

/// One run of `producer` on the slot's canvas: the run's ticket at once and – for a producer the app makes nothing with –
/// the failed, honestly marked version, the same chapter-draft save as every edit; Frame's and Render's runs wait for the host.
/// Returns the canvas's own events the run produced (TRANSFORMS §7): `canvas.started`, or
/// `canvas.refused` when the run is refused before it starts (a broken wire, an empty source –
/// refused, not failed; a prompt with a missing or unknown variable, #1177; a required input with nothing wired in –
/// an optional one runs empty, #1178), `canvas.failed` on the stub's finish; `canvas.succeeded` and
/// `canvas.picked` once real takes land and the pick moves. The run is made from the slot's `from`
/// when a change delivery knows the base's version, else from `based.seen`. A run for one `shot` records the shot and
/// the picked version it takes the rest from on its version (`Results::restart_for`).
fn run_once(
    doc: &mut Value,
    firing: Firing<'_>,
    producer: String,
    near: Point,
    shot: Option<&str>,
) -> Result<Vec<&'static str>, String> {
    let Firing { slot, canvas, weave, trail } = firing;
    let level = slot.level();
    // a paid spore runs only for a member an admin cleared (#1247): without the rule it does not start and its card
    // says why; with it an older refusal there goes
    let cleared_at = End { spore: producer.clone(), port: CLEARANCE_STOP.into() };
    if let Some(why) = weave.spores.iter().find(|spore| spore.id == producer).and_then(crate::clearance::refusal) {
        record_stop(doc, slot, &cleared_at, why)?;
        return Ok(vec![canvas_events::REFUSED]);
    }
    clear_stop(doc, slot, &cleared_at)?;
    let mut results = read(doc, &slot.chapter, &level)?
        .unwrap_or_else(|| Results::new(owner(&slot.chapter, &level)));
    // a wildcard that stands for nothing in this slot refuses the run before it starts (#1176)
    let here = wildcard::Context::slot(&slot.chapter, &slot.scene, &slot.representation);
    // so does a prompt that reads a name this use has no value for, or one nobody declares (#1177) – for a run for one
    // shot only that shot's prompt counts: it writes only that shot (MASTERS.md rule 11)
    // and so does a required input of the producer with nothing wired in; an optional one runs empty (#1178)
    let resolved = wildcard::unresolved(doc, Some(&here), &weave.spores).is_empty()
        && prompts_in(doc, slot, weave, shot)?.problems.is_empty()
        && inputs::missing(weave, &producer).is_empty();
    let version = canvas_version(doc, &slot.scene, &slot.representation)?;
    let made_here = frame::made(doc, &slot.chapter, &slot.scene, &slot.representation, weave, &producer).or_else(|| render::made(weave, &producer));
    let started = results
        .restart_for_trail(
            resolved.then(|| RunSpec {
                canvas: canvas.into(),
                version,
                from: slot
                    .from
                    .unwrap_or_else(|| seen(doc, &slot.scene, &slot.representation)),
                producer,
                near,
            }),
            shot.map(str::to_string),
            Some(trail.clone()),
        )
        .started;
    let Some(started) = started else {
        store(doc, &level, &results)?;
        return Ok(vec![canvas_events::REFUSED]);
    };
    // the built-in Frame's still and Render's video are made by the host and land later (`frame::land`, `render::land`): the run waits
    if let Some(Ok(_)) = made_here {
        store(doc, &level, &results)?;
        return Ok(vec![canvas_events::STARTED]);
    }
    let picker = PickSpore::in_weave(weave, "pick", Rule::Latest).unwrap_or_default();
    // a Frame or Render that cannot make its file fails with why; a producer the app does not make is not wired
    let takes = vec![Take::Failed(match made_here {
        Some(Err(why)) => why,
        _ => "this spore makes nothing in the app yet".into(),
    })];
    let finished = results.finish(&started, takes, &picker);
    record_based(doc, &slot.scene, &slot.representation, &results)?;
    store(doc, &level, &results)?;
    let mut produced = vec![canvas_events::STARTED];
    match finished {
        Finish::Finished { picked, .. } => {
            produced.push(canvas_events::SUCCEEDED);
            if picked.is_some() {
                produced.push(canvas_events::PICKED);
            }
        }
        _ => produced.push(canvas_events::FAILED),
    }
    Ok(produced)
}

/// One wire end a listener fires: the listener's event outlet and the inlet its thread ends at. `stop` = a condition
/// on the way keeps the event from it, with the sentence the end keeps.
struct Wired {
    fire: End,
    to: End,
    /// the thread that lands on `to` (#1197: the wire the canvas shows); none for a stopped end
    wire: Option<String>,
    stop: Option<String>,
    /// the loop spores (#1198) the end was reached through (or, on a stop, those on the event's path to the
    /// condition that kept it out), outermost first
    via: Vec<String>,
}

/// One wire end a published event reaches: the listening use, its canvas and authored weave, the
/// listener's fired outlet, and the inlet its wire ends at.
struct Target {
    slot: Slot,
    canvas: String,
    weave: Weave,
    fire: End,
    to: End,
    wire: Option<String>,
    stop: Option<String>,
    via: Vec<String>,
}

/// The wire ends the listeners of `spores` on `slot`'s canvas fire: each listener's event outlet and the ends it
/// reaches through the threads that leave it, the conditions on the way read for the whole output (`condition::gate`).
fn wired(doc: &Value, slot: &Slot, weave: &Weave, opaque: bool, listens: impl Fn(&sp::Spore) -> bool) -> Result<Vec<Wired>, String> {
    let mut found = Vec::new();
    for spore in weave.spores.iter().filter(|spore| listens(spore)) {
        let Some(port) = crate::weave::event_outlet(spore) else { continue };
        let fire = End { spore: spore.id.clone(), port: port.id.clone() };
        // a warning walk (#1197) reads no values: a condition passes unread, a loop spore is its own business
        let gate = if opaque { condition::unread(weave, &fire) } else { condition::gate(doc, slot, weave, &fire, None)? };
        let via = |to: &End| gate.via.iter().find(|(end, _)| end == to).map(|(_, ids)| ids.clone()).unwrap_or_default();
        let wire = |to: &End| gate.wires.iter().find(|(end, _)| end == to).map(|(_, id)| id.clone());
        found.extend(gate.ends.iter().map(|to| Wired { fire: fire.clone(), to: to.clone(), wire: wire(to), stop: None, via: via(to) }));
        found.extend(gate.stops.iter().map(|stop| Wired {
            fire: fire.clone(),
            to: stop.end.clone(),
            wire: None,
            stop: Some(stop.sentence.clone()),
            via: stop.through.clone(),
        }));
    }
    Ok(found)
}

/// Who hears `event` (TRANSFORMS §7, #1151): on the publishing use's own canvas its Here start
/// spores (`event:canvas:<name>`, `event:changed`); on every canvas use of the chapter – the
/// publisher's own included – the `event:address` spores whose stored address names the publisher's
/// use and the event (`listen_address`).
fn targets(doc: &Value, event: &Published, opaque: bool) -> Result<Vec<Target>, String> {
    let by = &event.by;
    let kind = event_kind(&event.name);
    let address = listen_address(&by.chapter, &by.scene, &by.representation, &event.name);
    let mut found = Vec::new();
    if let Some(canvas) = canvas(doc, &by.scene, &by.representation).map(str::to_string) {
        let weave = authored(doc, &by.chapter, &by.scene, &by.representation, &canvas, &by.representation)?;
        let ends = wired(doc, by, &weave, opaque, |spore| spore.kind == kind)?;
        found.extend(ends.into_iter().map(|wired| Target {
            slot: by.clone(),
            canvas: canvas.clone(),
            weave: weave.clone(),
            fire: wired.fire,
            to: wired.to,
            wire: wired.wire,
            stop: wired.stop,
            via: wired.via,
        }));
    }
    found.extend(addressed(doc, &by.chapter, &address, Some(by), opaque)?);
    Ok(found)
}

/// Who listens to `address` from outside (#1151, #1140): on every canvas use of the chapter the
/// enabled `event:address` spores storing it, and the wire ends they fire. `publisher` is the canvas
/// use that published the event, if one did (a target's event has none): its own listeners keep its
/// `from`.
fn addressed(doc: &Value, chapter: &str, address: &str, publisher: Option<&Slot>, opaque: bool) -> Result<Vec<Target>, String> {
    let mut found = Vec::new();
    let mut add = |slot: Slot, canvas: String, weave: Weave, ends: Vec<Wired>| {
        for wired in ends {
            found.push(Target {
                slot: slot.clone(),
                canvas: canvas.clone(),
                weave: weave.clone(),
                fire: wired.fire,
                to: wired.to,
                wire: wired.wire,
                stop: wired.stop,
                via: wired.via,
            });
        }
    };
    for (scene, representation) in slots(doc) {
        let Some(canvas) = canvas(doc, &scene, &representation).map(str::to_string) else {
            continue;
        };
        let weave = authored(doc, chapter, &scene, &representation, &canvas, &representation)?;
        let enabled: HashSet<String> = weave.spores.iter()
            .filter(|spore| spore.kind == "event:address" && spore.address == address)
            .map(|spore| listener_on(doc, chapter, &scene, &representation, spore).map(|on| (spore.id.clone(), on)))
            .collect::<Result<Vec<_>, _>>()?.into_iter().filter_map(|(id, on)| on.then_some(id)).collect();
        // the publisher's own `from` stays with its own listeners: the same base, the same version
        let slot = match publisher {
            Some(by) if (scene.as_str(), representation.as_str()) == (by.scene.as_str(), by.representation.as_str()) => by.clone(),
            _ => Slot::new(chapter, &scene, &representation),
        };
        let ends = wired(doc, &slot, &weave, opaque, |spore| enabled.contains(&spore.id))?;
        if ends.is_empty() {
            continue;
        }
        add(slot, canvas, weave, ends);
    }
    Ok(found)
}

/// A target firing's hand-placed point when the canvas has one; a delivered run's versions land at
/// the origin corner else.
fn target_near(target: &Target) -> Point {
    target
        .weave
        .canvas
        .as_ref()
        .and_then(|doc| doc.placed.as_ref())
        .and_then(|placed| placed.get(&target.to.spore))
        .cloned()
        .unwrap_or(Point { x: 0.0, y: 0.0 })
}

fn same_use(left: &Slot, right: &Slot) -> bool {
    left.chapter == right.chapter && left.scene == right.scene && left.representation == right.representation
}

/// All wire ends one published event reaches, fired per canvas use: every end a listener reaches is
/// one root of `fire_many`, so fan-out order and downstream chains follow the same rules as a play
/// by hand. An end already on the event's trail is the loop closing: it does not fire, its canvas
/// keeps the stopped sentence, and the chain goes on through the ends that are still fresh.
fn fire_targets(doc: &mut Value, targets: Vec<Target>, source_trail: &StoryTrail) -> Result<Vec<Published>, String> {
    let mut done = vec![false; targets.len()];
    let mut events = Vec::new();
    for first in 0..targets.len() {
        if done[first] {
            continue;
        }
        let mut group = vec![first];
        for next in (first + 1)..targets.len() {
            if !done[next]
                && same_use(&targets[first].slot, &targets[next].slot)
                && targets[first].canvas == targets[next].canvas
                && targets[first].fire == targets[next].fire
            {
                group.push(next);
            }
        }
        let target = &targets[first];
        let mut fresh: Vec<(usize, End)> = Vec::new();
        for index in &group {
            let end = targets[*index].to.clone();
            if fresh.iter().any(|(_, fired)| *fired == end) {
                continue;
            }
            // a condition kept the event from this end: it keeps the condition's sentence and does not fire;
            // the running loops on the event's exact path to it end (#1198 unit 4)
            if let Some(sentence) = &targets[*index].stop {
                record_stop(doc, &target.slot, &end, sentence.clone())?;
                end_loops(doc, &target.slot, &targets[*index].via)?;
                continue;
            }
            let entry = trail_entry(&target.slot, &end);
            if !targets[*index].via.is_empty() {
                // through loop spores (#1198) the trail does not stop the chain: each loop counts its own rounds
                match loop_stop(doc, &target.slot, &target.weave, source_trail, &targets[*index].via)? {
                    Some(sentence) => record_stop(doc, &target.slot, &end, sentence)?,
                    None => fresh.push((*index, end)),
                }
            } else if source_trail.fires(&entry) {
                let sentence = event_rules::stopped_sentence(source_trail, &entry);
                record_stop(doc, &target.slot, &end, sentence)?;
            } else {
                fresh.push((*index, end));
            }
        }
        if fresh.is_empty() {
            for index in group {
                done[index] = true;
            }
            continue;
        }
        let ends: Vec<End> = fresh.iter().map(|(_, end)| end.clone()).collect();
        let mut trail = trail_with(&target.slot, source_trail.clone(), &ends);
        let mut loops: Vec<&str> = Vec::new();
        for (index, _) in &fresh {
            for id in &targets[*index].via {
                if !loops.contains(&id.as_str()) {
                    loops.push(id.as_str());
                }
            }
        }
        count_rounds(&target.slot, &mut trail, loops.iter().copied());
        for id in loops.iter().copied() {
            note_loop(doc, &target.slot, id, trail.rounds(&loop_key(&target.slot, id)), LoopPhase::Running)?;
        }
        let near = target_near(&targets[fresh[0].0]);
        let firing = Firing { slot: &target.slot, canvas: &target.canvas, weave: &target.weave, trail: &trail };
        let produced = fire_many(doc, firing, &ends, near, None)?;
        events.extend(published(&target.slot, produced, &trail));
        for index in group {
            done[index] = true;
        }
    }
    Ok(events)
}

/// The base's version a use's `event:changed` listeners need not hear again: the highest of what
/// the use reviewed (`based.seen`), what its newest version was made from and what the listeners
/// last heard (`Results::heard`).
fn heard(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<u32, String> {
    let results = read(doc, chapter, &level(scene, representation))?;
    let made = results
        .as_ref()
        .and_then(|results| results.items().iter().map(|item| item.made_by.from).max());
    let heard = results.as_ref().and_then(Results::heard);
    Ok(seen(doc, scene, representation)
        .max(made.unwrap_or(0))
        .max(heard.unwrap_or(0)))
}

/// The uses whose base moved past what they heard (#1151, §4 the wired rerun): every canvas use of
/// the chapter with a wired `event:changed` spore and a base whose current version `version_of`
/// tells (the host's held draft versions – a `scene:` base's draft version), with that version.
/// Read only: the host asks it before it opens a draft edit for `changed`.
pub fn changes_due(
    doc: &Value,
    chapter: &str,
    version_of: impl Fn(&str) -> Option<u32>,
) -> Result<Vec<(String, String, u32)>, String> {
    let kind = event_kind(CHANGED);
    let mut due = Vec::new();
    for (scene, representation) in slots(doc) {
        let Some(base) = base(doc, &scene, &representation) else {
            continue;
        };
        let Some(current) = version_of(&base.address) else {
            continue;
        };
        if current <= heard(doc, chapter, &scene, &representation)? {
            continue;
        }
        let Some(canvas) = canvas(doc, &scene, &representation) else {
            continue;
        };
        let weave = authored(doc, chapter, &scene, &representation, canvas, &representation)?;
        if wired(doc, &Slot::new(chapter, &scene, &representation), &weave, false, |spore| spore.kind == kind)?.is_empty() {
            continue;
        }
        due.push((scene, representation, current));
    }
    Ok(due)
}

/// The base's draft version bump delivered (#1151, TRANSFORMS §4/§7): every use `changes_due` names
/// records the version as heard and publishes `changed` to its `event:changed` listeners, whose
/// wires fire as any delivery – a run made from that version, hop-capped. `true` = the document
/// changed and a save should follow.
pub fn changed(
    doc: &mut Value,
    chapter: &str,
    version_of: impl Fn(&str) -> Option<u32>,
) -> Result<bool, String> {
    let due = changes_due(doc, chapter, version_of)?;
    for (scene, representation, current) in &due {
        let level = level(scene, representation);
        let mut results =
            read(doc, chapter, &level)?.unwrap_or_else(|| Results::new(owner(chapter, &level)));
        results.hear(*current);
        store(doc, &level, &results)?;
        let mut by = Slot::new(chapter, scene, representation);
        by.from = Some(*current);
        deliver(doc, vec![Published { by, name: CHANGED.into(), trail: StoryTrail::new() }])?;
    }
    Ok(!due.is_empty())
}

/// The results document back into the chapter under the slot's level, key order stable across equivalent edits.
fn store(doc: &mut Value, level: &str, results: &Results) -> Result<(), String> {
    let mut document = serde_json::to_value(results).map_err(|why| why.to_string())?;
    document.sort_all_objects();
    let map = doc
        .as_object_mut()
        .ok_or("The chapter document is no object.")?
        .entry("spore_results")
        .or_insert_with(|| Value::Object(Default::default()));
    map.as_object_mut()
        .ok_or("The chapter's spore_results is no object.")?
        .insert(level.into(), Value::String(document.to_string()));
    Ok(())
}

/// One canvas command on the slot's results (move, group, pick, delete, fold, policy), written back into the
/// chapter document under `spore_results`. `true` = the document changed and a save should follow; `false` = the
/// command changed nothing, as `apply_command` says.
pub fn edit(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    command: Command,
) -> Result<bool, String> {
    let level = level(scene, representation);
    let Some(mut results) = read(doc, chapter, &level)? else {
        return Err("There are no owned results for this canvas use.".into());
    };
    let before = results.picked().map(|item| item.id);
    if !results.apply_command(command) {
        return Ok(false);
    }
    let picked = results.picked().map(|item| item.id);
    record_based(doc, scene, representation, &results)?;
    store(doc, &level, &results)?;
    // a version picked is one of the canvas's own events (§7): its listeners in the chapter fire
    if picked.is_some() && picked != before {
        deliver(
            doc,
            vec![Published {
                by: Slot::new(chapter, scene, representation),
                name: canvas_events::PICKED.into(),
                trail: StoryTrail::new(),
            }],
        )?;
    }
    Ok(true)
}

/// One canvas command on the slot's canvas (move, add, remove spores, wires, a prompt's text, a declared name). At
/// the canvas's home (§6a.2) it is written back into the chapter's `canvases` map, `version` bumped, as
/// `authoring::edit` says. On an instance – a shipped canvas that is never stored is always one – a parameter or a
/// place is an overwrite, a spore added and a wire to or from one an addition, both kept with the use in its results
/// (MASTERS.md rule 7, `CanvasDoc::over`): the master and every other instance stay as they are. A change of the
/// master's own spores or wires makes the canvas a copy named after its slot and lands on it (`CanvasDoc::makes_copy`,
/// `edit_on_copy`): the slot's ref then names the copy. The editor and the MCP's driver both change a canvas here.
/// `true` = changed.
pub fn canvas_edit(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    command: &authoring::edit::Command,
) -> Result<bool, String> {
    let level = level(scene, representation);
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Err("The slot has no canvas.".into());
    };
    let slot = owner(chapter, &level);
    let master = master_of(doc, scene, representation, &canvas)?;
    // the authored weave for the socket checks: the weave as this use reads it, the slot's own source injected
    let check = authored(doc, chapter, scene, representation, &canvas, representation)?;
    if master.use_at(&slot).locked() {
        let mut results = read(doc, chapter, &level)?.unwrap_or_else(|| Results::new(slot.clone()));
        let own = results.over(&canvas);
        if master.makes_copy(command, &own) {
            return edit_on_copy(doc, chapter, scene, representation, command);
        }
        let Some(own) = master.over(&slot, &check, command, &own)? else {
            return Ok(false);
        };
        results.set_over(&canvas, own);
        store(doc, &level, &results)?;
        return Ok(true);
    }
    let mut stored = master;
    if !stored.edit(&slot, &check, command)? {
        return Ok(false);
    }
    authoring::store(doc, &stored)?;
    Ok(true)
}

/// An instance's change of its master's own weave (MASTERS.md rule 7): the canvas as the use reads it – its overwrites
/// and additions folded in – becomes a copy for the slot (`clone_for_slot`) and the command lands on the copy. The
/// outside listeners the use had switched on stay on: no pick was made, the slot only went its own
/// way. A refused command, or one that changes nothing, makes no copy and leaves `doc` as it is.
fn edit_on_copy(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    command: &authoring::edit::Command,
) -> Result<bool, String> {
    let live = live_listeners(doc, chapter, scene, representation)?;
    let mut next = doc.clone();
    let copy = clone_for_slot(&mut next, chapter, scene, representation)?.ok_or("The slot has no canvas.")?;
    if !live.is_empty() {
        let mut stored = authoring::read(&next, &copy)?.ok_or("The copy was not stored.")?;
        for spore in stored.spores.iter().filter(|spore| live.contains(&spore.id)) {
            stored.listeners_off.remove(&crate::menu::listener_key(spore));
        }
        authoring::store(&mut next, &stored)?;
    }
    if !canvas_edit(&mut next, chapter, scene, representation, command)? {
        return Ok(false);
    }
    *doc = next;
    Ok(true)
}

/// The outside listeners live at this use, by spore id.
fn live_listeners(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Vec<String>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else { return Ok(Vec::new()) };
    let mut live = Vec::new();
    for spore in authored(doc, chapter, scene, representation, canvas, representation)?.spores {
        if crate::menu::is_outside_event(&spore) && listener_on(doc, chapter, scene, representation, &spore)? {
            live.push(spore.id);
        }
    }
    Ok(live)
}

/// The spore ids taken on the slot's canvas: those the use reads, those its master holds (one may be left out here),
/// and `source`, which stays free for the use's own injected source.
pub fn taken_spore_ids(doc: &Value, scene: &str, representation: &str) -> Result<Vec<String>, String> {
    let mut read = use_canvas(doc, scene, representation)?.ok_or("The slot has no canvas.")?;
    read.spores.extend(master(doc, scene, representation)?.into_iter().flat_map(|master| master.spores));
    let mut taken: Vec<String> = read.spores.into_iter().map(|spore| spore.id).collect();
    taken.push(builtin::SOURCE.into());
    Ok(taken)
}

/// A spore id free on the slot's canvas: none the use reads, none its master holds (one may be left out here).
pub fn free_spore_id(doc: &Value, scene: &str, representation: &str, name: &str) -> Result<String, String> {
    let taken = taken_spore_ids(doc, scene, representation)?;
    Ok(crate::add::free_spore_id(name, &taken))
}

/// The overwrites the slot's use holds over its master (MASTERS.md rule 7), each with the spore it is on and its mark:
/// the master's value moved since it was overwritten (the overwrite holds), or the spore left the master.
pub fn overwrites(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Vec<authoring::Overwritten>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(Vec::new());
    };
    let Some(results) = read(doc, chapter, &level(scene, representation))? else {
        return Ok(Vec::new());
    };
    let own = results.over(canvas);
    if own.overwrites.is_empty() {
        return Ok(Vec::new());
    }
    let master = master_of(doc, scene, representation, canvas)?;
    authoring::overwritten(&master, &own)
}

/// The spores and wires the slot's use adds over its master (MASTERS.md rule 7), spores first, each with its state:
/// laid over, or kept by the use because the master took its id since, or a wire with an end that is gone.
pub fn additions(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Vec<authoring::Added>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(Vec::new());
    };
    let Some(results) = read(doc, chapter, &level(scene, representation))? else {
        return Ok(Vec::new());
    };
    let own = results.over(canvas);
    if own.spores.is_empty() && own.threads.is_empty() {
        return Ok(Vec::new());
    }
    let master = master_of(doc, scene, representation, canvas)?;
    Ok(authoring::added(&master, &own))
}

/// What a take-back gives back to the master: one overwrite by its place, everything of one spore – its overwrites,
/// and the spore itself with its wires and place where the use added it – or one wire the use added. A spore (with its
/// wires) or wire of the master's the use left out comes back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeBack {
    At(Vec<String>),
    Spore(String),
    Thread(String),
}

/// Take back what the use lays over its master (MASTERS.md rule 7): it reads the master's again there. `true` =
/// changed.
pub fn take_back(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    which: &TakeBack,
) -> Result<bool, String> {
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Err("The slot has no canvas.".into());
    };
    let level = level(scene, representation);
    let Some(mut results) = read(doc, chapter, &level)? else {
        return Ok(false);
    };
    let before = results.over(&canvas);
    let mut own = before.clone();
    match which {
        TakeBack::Spore(id) if own.without_spores.remove(id) => {
            let master = master_of(doc, scene, representation, &canvas)?;
            let there = |end: &End| !own.without_spores.contains(&end.spore);
            let back = master.threads.iter().filter(|wire| (wire.from.spore == *id || wire.to.spore == *id) && there(&wire.from) && there(&wire.to));
            for wire in back {
                own.without_threads.remove(&wire.id);
            }
        }
        TakeBack::Thread(id) => {
            own.without_threads.remove(id);
        }
        _ => {}
    }
    own.overwrites.retain(|overwrite| match which {
        TakeBack::At(at) => overwrite.at != *at,
        TakeBack::Spore(id) => authoring::spore_of(&overwrite.at) != Some(id.as_str()),
        TakeBack::Thread(_) => true,
    });
    match which {
        TakeBack::At(_) => {}
        // a wire the use drew to a spore of the master's stays: only an added spore takes its wires with it
        TakeBack::Spore(id) if own.adds_spore(id) => {
            own.spores.retain(|spore| spore.id != *id);
            own.threads.retain(|thread| thread.from.spore != *id && thread.to.spore != *id);
        }
        TakeBack::Spore(_) => {}
        TakeBack::Thread(id) => own.threads.retain(|thread| thread.id != *id),
    }
    if own == before {
        return Ok(false);
    }
    results.set_over(&canvas, own);
    store(doc, &level, &results)?;
    Ok(true)
}

/// What the canvas float shows over the use (§6a.3): "Instance of <name>" while the slot shares the
/// weave, "copy of <name> v<version>" on a copy's note; none on a canvas at home without one.
pub fn canvas_label(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<String>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(None);
    };
    let resolved = master_of(doc, scene, representation, canvas)?;
    let slot = owner(chapter, &level(scene, representation));
    Ok(match (resolved.use_at(&slot), &resolved.clone_of) {
        (Use::Instance, _) => Some(format!("Instance of {}", resolved.name)),
        (_, Some(of)) => Some(format!("copy of {} v{}", of.name, of.version)),
        _ => None,
    })
}

/// Open a canvas by its `generator:<id>` ref: the stored document the chapter's `canvases` map holds,
/// or none (a shipped canvas, or a ref that names no stored canvas). A broken or foreign document is
/// refused, never opened.
pub fn canvas_doc(doc: &Value, canvas: &str) -> Result<Option<authoring::CanvasDoc>, String> {
    authoring::read(doc, canvas)
}

/// How the slot holds the canvas its `ref` names (TRANSFORMS §6a.1): `Use::Home` when the stored
/// canvas's home is this slot (it may change the weave), `Use::Instance` when it shares its master's
/// (`canvas_edit` says what a change is there). `None` when the slot's `ref` names no canvas.
pub fn canvas_use(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<Use>, String> {
    let slot = owner(chapter, &level(scene, representation));
    Ok(master(doc, scene, representation)?.map(|held| held.use_at(&slot)))
}

/// Whether an outside listener is live at this use. Instance switches never edit the shared weave.
pub fn listener_on(doc: &Value, chapter: &str, scene: &str, representation: &str, spore: &sp::Spore) -> Result<bool, String> {
    if !crate::menu::is_outside_event(spore) { return Ok(true); }
    let canvas = canvas(doc, scene, representation).ok_or("The slot has no canvas.")?;
    let key = crate::menu::listener_key(spore);
    if let Some(stored) = held(doc, scene, representation)? {
        if stored.use_at(&owner(chapter, &level(scene, representation))) == Use::Home {
            return Ok(!stored.listeners_off.contains(&key));
        }
    }
    let key = format!("{canvas}/{key}");
    Ok(read(doc, chapter, &level(scene, representation))?.is_some_and(|results| results.switched.contains(&key)))
}

/// Switch the listener on this slot, or on the authored spore at its home.
pub fn switch_listener(doc: &mut Value, chapter: &str, scene: &str, representation: &str, id: &str) -> Result<bool, String> {
    let canvas = canvas(doc, scene, representation).ok_or("The slot has no canvas.")?.to_string();
    let weave = authored(doc, chapter, scene, representation, &canvas, representation)?;
    let spore = weave.spores.iter().find(|spore| spore.id == id && crate::menu::is_outside_event(spore))
        .ok_or("This spore is no outside listener.")?;
    let on = listener_on(doc, chapter, scene, representation, spore)?;
    let key = crate::menu::listener_key(spore);
    let level = level(scene, representation);
    if let Some(mut stored) = held(doc, scene, representation)? {
        if stored.use_at(&owner(chapter, &level)) == Use::Home {
            if on { stored.listeners_off.insert(key); } else { stored.listeners_off.remove(&key); }
            stored.version = stored.version.checked_add(1).ok_or("The canvas version is exhausted.")?;
            authoring::store(doc, &stored)?;
            return Ok(true);
        }
    }
    let mut results = read(doc, chapter, &level)?.unwrap_or_else(|| Results::new(owner(chapter, &level)));
    let key = format!("{canvas}/{key}");
    if on { results.switched.remove(&key); } else { results.switched.insert(key); }
    store(doc, &level, &results)?;
    Ok(true)
}

/// A slot pointed at a canvas anew is a fresh use of it: its listener switches and its overwrites go.
fn reset_use(doc: &mut Value, level: &str) -> Result<(), String> {
    if let Some(text) = doc.get_mut("spore_results").and_then(|map| map.get_mut(level)) {
        let mut results: Results = serde_json::from_str(text.as_str().ok_or("The results are not text.")?).map_err(|why| why.to_string())?;
        results.switched.clear();
        results.deferred_events.clear();
        results.over = None;
        *text = Value::String(serde_json::to_string(&results).map_err(|why| why.to_string())?);
    }
    Ok(())
}

/// A Library file picked or uploaded for a shot's picture slot (#1184, TRANSFORMS §6 "Upload and Library"): the shot's
/// `asset` names the file's address (`image:<path>` / `video:<path>`, `@scutoons/content` Shot.asset) and nothing
/// else of the shot moves; a canvas it held stays in the chapter's `canvases` as an orphan (§6). `true` = the document
/// changed. A slot of another kind takes its files as a piece, not here.
pub fn use_file(doc: &mut Value, scene: &str, representation: &str, address: &str) -> Result<bool, String> {
    if shot_slot(representation).is_none() {
        return Err("Only a shot's picture takes a file here.".into());
    }
    let file = ["image:", "video:"].iter().any(|kind| address.strip_prefix(kind).is_some_and(|path| !path.is_empty() && !path.contains(char::is_whitespace)));
    if !file {
        return Err(format!("{address} is no picture or clip of the Library."));
    }
    let shot = rep_of_mut(doc, scene, representation).ok_or("The slot is no shot of this scene.")?;
    let changed = point_at(shot, representation, address, None)?;
    pinned::prune(doc);
    Ok(changed)
}

/// Use a canvas as the slot's instance (§6a.1, the default a pick gives): the slot's `ref` names the
/// same `generator:<id>`, the weave stays shared and locked. A canvas the chapter holds and a shipped one have no
/// catalog version, so the slot has no pin; a stored master comes in with its version (`pinned::take_version`).
/// `true` = the document changed.
/// Refused when `canvas` names no canvas the chapter holds and none the platform ships.
pub fn use_as_instance(
    doc: &mut Value,
    scene: &str,
    representation: &str,
    canvas: &str,
) -> Result<bool, String> {
    if rep_of(doc, scene, representation).is_none() {
        return Err("The slot is no representation of this scene.".into());
    }
    if authoring::read(doc, canvas)?.is_none() && !builtin::ships(canvas) {
        return Err(format!("{canvas} is no canvas."));
    }
    let rep = rep_of_mut(doc, scene, representation).ok_or("The slot is no representation of this scene.")?;
    let changed = point_at(rep, representation, canvas, None)?;
    // a canvas back in use is no longer put away (§6)
    if changed {
        reset_use(doc, &level(scene, representation))?;
        if let Some(mut stored) = authoring::read(doc, canvas)? {
            if stored.archived {
                stored.archived = false;
                authoring::store(doc, &stored)?;
            }
        }
        pinned::prune(doc);
    }
    Ok(changed)
}

/// Make the slot's canvas a copy for the slot (§6a.1; §6a.3: the copy is named after its slot and
/// carries "copy of" as a note): the weave copied as the use reads it, its overwrites
/// and additions folded in – never the source, the runs, the versions or the pick – stored in the chapter's `canvases` under a collision-safe
/// `generator:<id>`, its home this slot, and the slot's `ref` pointed at it. The slot's results stay
/// (an in-place clone keeps the runs it made here). Returns the clone's address; `None` when the
/// slot's `ref` names no canvas.
pub fn clone_for_slot(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<String>, String> {
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Ok(None);
    };
    let master = master_of(doc, scene, representation, &canvas)?;
    let level = level(scene, representation);
    // what the use lays over the master becomes the copy's own weave: it leaves the use with it
    let mut results = read(doc, chapter, &level)?;
    let own = results.as_ref().map(|results| results.over(&canvas)).unwrap_or_default();
    let source = authoring::overlaid(&master, &own)?;
    let name = authoring::free_name(doc, representation);
    let id = authoring::free_id(doc, representation);
    let home = owner(chapter, &level);
    let clone = authoring::clone(&source, &name, &id, &home)?;
    authoring::store(doc, &clone)?;
    if let Some(results) = results.as_mut().filter(|_| !own.is_empty()) {
        results.set_over(&canvas, Default::default());
        store(doc, &level, results)?;
    }
    let rep = rep_of_mut(doc, scene, representation).ok_or("The slot is no representation of this scene.")?;
    point_at(rep, representation, &clone.id, None)?;
    pinned::prune(doc);
    Ok(Some(clone.id))
}

/// A new canvas for the slot (TRANSFORMS §6, the Library selection's "Weave" beside Upload): a stored
/// canvas named after the slot, its home this slot, the slot's source woven in (the stored "source"
/// wire – the source spore itself is injected per use), the required output spore locked to what the
/// slot takes, the pick spore before it and a "by hand" event spore. Where a built-in spore makes that
/// output from that source the canvas starts as the default (U11b: the built-in Render is placed and
/// wired). The slot's `ref` is pointed at the new canvas; a canvas the slot held before stays in the
/// chapter's `canvases` as an orphan (§6: orphans stay). Returns the new canvas's address; `None` only
/// when the draft changed nothing – every error is a refusal with a sentence.
pub fn weave_for_slot(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<String>, String> {
    let Some(rep) = rep_of(doc, scene, representation) else {
        return Err("The slot is no representation of this scene.".into());
    };
    let kind = rep.get("kind").and_then(Value::as_str).unwrap_or_default().to_string();
    // a webtoon slice's picture slot (`<rep>/slices/<index>/image`) takes a still (#1114);
    // a plain slot's kind says what its canvas's required output must be
    let takes = match (slice_index(representation), kind.as_str()) {
        // a shot's picture slot takes a still (#1184, MASTERS §3 "a shot's picture")
        _ if shot_slot(representation).is_some() => (sp::Signal::Picture, Some(sp::CarriedKind::Still)),
        (Some(_), "webtoon") => (sp::Signal::Picture, Some(sp::CarriedKind::Still)),
        (Some(_), _) => return Err("a slice's picture canvas belongs to a webtoon.".into()),
        (None, _) => builtin::takes(&kind).ok_or_else(|| format!("a {kind} slot takes no canvas."))?,
    };
    let render = builtin::renders(&takes, base(doc, scene, representation).as_ref());
    let name = authoring::free_name(doc, representation);
    let id = authoring::free_id(doc, representation);
    let home = owner(chapter, &level(scene, representation));
    let (spores, threads) = builtin::fresh(&id, representation, takes, render);
    let stored = authoring::CanvasDoc {
        canvas: authoring::FORMAT,
        id: id.clone(),
        name,
        home,
        version: 1,
        clone_of: None,
        archived: false,
        listeners_off: Default::default(),
        variables: Default::default(),
        spores,
        threads,
        stubs: Vec::new(),
        layout: None,
    };
    authoring::store(doc, &stored)?;
    let rep = rep_of_mut(doc, scene, representation).ok_or("The slot is no representation of this scene.")?;
    point_at(rep, representation, &id, None)?;
    pinned::prune(doc);
    Ok(Some(id))
}

/// The kind word the canvas's required output yields, for the Library pick's "what fits" (§6): the
/// carried kind of the output spore's inlet ("video", "still"), else its signal's ("audio").
/// `None` when the canvas carries no output spore; an error when `canvas` names no canvas at all.
pub fn canvas_output(doc: &Value, canvas: &str) -> Result<Option<String>, String> {
    Ok(output_of(&authoring::resolve(doc, canvas, None, canvas)?))
}

/// `canvas_output` of a canvas document at hand: a master before it is taken, a slot's at its pin.
pub fn output_of(canvas: &authoring::CanvasDoc) -> Option<String> {
    let output = canvas
        .spores
        .iter()
        .find(|spore| spore.id == builtin::OUTPUT)
        .and_then(|spore| spore.interface.as_ref())
        .and_then(|interface| {
            interface
                .items
                .iter()
                .find(|item| item.dir == protocol::spore_network::Direction::In)
        });
    output.map(|item| {
        item.kinds
            .as_ref()
            .and_then(|kinds| kinds.first())
            .map_or_else(|| item.signal.as_str().to_string(), |k| k.as_str().to_string())
    })
}

fn rep_of_mut<'a>(doc: &'a mut Value, scene: &str, id: &str) -> Option<&'a mut Value> {
    let (list, id) = match shot_slot(id) {
        Some(shot) => ("shots", shot),
        None => ("representations", id.split_once("/slices/").map_or(id, |(rep, _)| rep)),
    };
    doc.get_mut("scenes")?
        .as_array_mut()?
        .iter_mut()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(scene))?
        .get_mut(list)?
        .as_array_mut()?
        .iter_mut()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(id))
}

/// `<representation>/slices/<zero-based index>/image` → the representation's own id and the slice's
/// index; `None` on a plain representation.
fn slice_index(representation: &str) -> Option<(&str, usize)> {
    let (rep, path) = representation.split_once("/slices/")?;
    let index = path.strip_suffix("/image")?.parse().ok()?;
    Some((rep, index))
}

/// Point the slot at `canvas` (a representation's `ref`, a webtoon slice's `image` for
/// `<rep>/slices/<index>/image`, #1114, or a shot's `asset`) and at the master's version it takes: the `pin`
/// beside it, gone with `None`. Nothing else of the object moves. `true` = the document changed. `rep` is the slot's
/// representation (the slice's parent) or shot, as `rep_of_mut` resolves it.
fn point_at(rep: &mut Value, representation: &str, canvas: &str, pin: Option<&Pin>) -> Result<bool, String> {
    let (field, place) = if shot_slot(representation).is_some() {
        ("asset", rep)
    } else if let Some((_, index)) = slice_index(representation) {
        let slice = rep
            .get_mut("slices")
            .and_then(Value::as_array_mut)
            .and_then(|slices| slices.get_mut(index))
            .ok_or_else(|| format!("The webtoon has no slice {index}."))?;
        ("image", slice)
    } else {
        ("ref", rep)
    };
    let place = place.as_object_mut().ok_or("The slot is no object.")?;
    let pin = pin.map(serde_json::to_value).transpose().map_err(|why| why.to_string())?;
    if place.get(field).and_then(Value::as_str) == Some(canvas) && place.get(pinned::PIN) == pin.as_ref() {
        return Ok(false);
    }
    place.insert(field.into(), Value::String(canvas.into()));
    match pin {
        Some(pin) => place.insert(pinned::PIN.into(), pin),
        None => place.remove(pinned::PIN),
    };
    Ok(true)
}

/// The stored canvases no slot references (TRANSFORMS §6: "orphans stay, archive or delete on
/// demand"): the chapter's `canvases` keys minus every representation's `ref` and every webtoon
/// slice's `image`. A pinned master's version is no canvas of the chapter's own (`pinned::prune`).
pub fn orphans(doc: &Value) -> Vec<String> {
    let used: HashSet<String> = slots(doc)
        .iter()
        // a pinned slot stands on its master's version, not on a chapter canvas of the same address
        .filter(|(scene, representation)| !matches!(pinned::pin(doc, scene, representation), Ok(Some(_))))
        .filter_map(|(scene, representation)| canvas(doc, scene, representation).map(str::to_string))
        .collect();
    doc.get("canvases")
        .and_then(Value::as_object)
        .map(|map| map.keys().filter(|id| !id.contains('@') && !used.contains(*id)).cloned().collect())
        .unwrap_or_default()
}

/// Archive or unarchive an orphan canvas (§6: "orphans stay, archive or delete on demand"): a stored
/// canvas no slot references keeps its document but leaves the tiles. Refused while any slot's
/// `ref` or a slice's `image` still names it, and on a canvas the chapter does not hold.
pub fn archive_canvas(doc: &mut Value, canvas: &str, archived: bool) -> Result<bool, String> {
    if !orphans(doc).iter().any(|id| id == canvas) {
        return Err("Only an orphan can be archived: a slot still uses this canvas.".into());
    }
    let Some(mut stored) = authoring::read(doc, canvas)? else {
        return Err(format!("{canvas} is no stored canvas."));
    };
    if stored.archived == archived {
        return Ok(false);
    }
    stored.archived = archived;
    authoring::store(doc, &stored)?;
    Ok(true)
}

/// Delete an orphan canvas (§6): its document leaves the chapter's `canvases` map. Refused while
/// any slot's `ref` or a slice's `image` still names it; a canvas that is none is refused too.
pub fn delete_canvas(doc: &mut Value, canvas: &str) -> Result<bool, String> {
    if !orphans(doc).iter().any(|id| id == canvas) {
        return Err("Only an orphan can be deleted: a slot still uses this canvas.".into());
    }
    doc.get_mut("canvases")
        .and_then(Value::as_object_mut)
        .and_then(|map| map.remove(canvas))
        .map(|_| true)
        .ok_or_else(|| format!("{canvas} is no stored canvas."))
}

/// the chapter's map of each use's own prompt values (`StoryChapter.own_values`, #1177), keyed by the use's level
pub const OWN_VALUES: &str = "own_values";

/// The own values the slot's use holds (MASTERS.md rule 6): empty when it set none. A broken entry is refused.
pub fn own_values(doc: &Value, scene: &str, representation: &str) -> Result<variables::OwnValues, String> {
    match doc.get(OWN_VALUES).and_then(|map| map.get(level(scene, representation))) {
        None => Ok(variables::OwnValues::default()),
        Some(stored) => serde_json::from_value(stored.clone()).map_err(|why| format!("The slot's own values are broken: {why}")),
    }
}

fn store_own(doc: &mut Value, level: &str, own: &variables::OwnValues) -> Result<(), String> {
    let holder = doc.as_object_mut().ok_or("The chapter document is no object.")?;
    if own.0.is_empty() {
        if let Some(map) = holder.get_mut(OWN_VALUES).and_then(Value::as_object_mut) {
            map.remove(level);
            if map.is_empty() {
                holder.remove(OWN_VALUES);
            }
        }
        return Ok(());
    }
    let value = serde_json::to_value(own).map_err(|why| why.to_string())?;
    holder
        .entry(OWN_VALUES)
        .or_insert_with(|| Value::Object(Default::default()))
        .as_object_mut()
        .ok_or("The chapter's own_values is no object.")?
        .insert(level.into(), value);
    Ok(())
}

/// The names the slot's canvas declares as the master's own (`CanvasDoc.variables`), as its use reads them – an
/// instance's overwrite of them included; a shipped canvas declares none of its own.
pub fn declared(doc: &Value, scene: &str, representation: &str) -> Result<variables::Declared, String> {
    if canvas(doc, scene, representation).is_none() {
        return Err("The slot has no canvas.".into());
    }
    Ok(use_canvas(doc, scene, representation)?.map(|read| read.variables).unwrap_or_default())
}

/// the shots of the slot's story scene, by id: the parts a prompt is evaluated for
fn shots(doc: &Value, scene: &str) -> Vec<String> {
    doc.get("scenes")
        .and_then(Value::as_array)
        .and_then(|scenes| scenes.iter().find(|s| s.get("id").and_then(Value::as_str) == Some(scene)))
        .and_then(|s| s.get("shots"))
        .and_then(Value::as_array)
        .map(|shots| shots.iter().filter_map(|shot| shot.get("id").and_then(Value::as_str).map(str::to_string)).collect())
        .unwrap_or_default()
}

/// The parts a prompt of the slot's canvas is evaluated for: the shots of its story scene; none for a shot's picture,
/// which is one output of one shot (MASTERS.md rule 2) and evaluates once, for that shot.
pub(crate) fn parts(doc: &Value, scene: &str, representation: &str) -> Vec<String> {
    if shot_slot(representation).is_some() {
        return Vec::new();
    }
    shots(doc, scene)
}

/// Set one own value on the slot's use (#1177, rule 7: an overwrite on the instance, never a copy of the canvas): the
/// variable `name` the slot's master declares, for the whole output (`part` = `None`) or one shot of the slot's story
/// scene. `true` = the document changed.
pub fn set_own(
    doc: &mut Value,
    scene: &str,
    representation: &str,
    name: &str,
    part: Option<&str>,
    text: &str,
) -> Result<bool, String> {
    if !declared(doc, scene, representation)?.contains(name) {
        variables::declarable(name)?;
        return Err(format!("The master declares no {{{name}}}."));
    }
    if let Some(part) = part {
        if shot_slot(representation).is_some() {
            return Err(format!("A shot's picture is one output: set {{{name}}} for it without a shot."));
        }
        if !shots(doc, scene).iter().any(|shot| shot == part) {
            return Err(format!("{part} is no shot of this story scene."));
        }
    }
    let mut own = own_values(doc, scene, representation)?;
    let before = own.clone();
    own.set(name, part, text)?;
    if own == before {
        return Ok(false);
    }
    store_own(doc, &level(scene, representation), &own)?;
    Ok(true)
}

/// Take one own value back on the slot's use (the master's again): the whole variable (`part` = `None`) or one shot's.
/// `true` = the document changed.
pub fn clear_own(doc: &mut Value, scene: &str, representation: &str, name: &str, part: Option<&str>) -> Result<bool, String> {
    let mut own = own_values(doc, scene, representation)?;
    if !own.clear(name, part) {
        return Ok(false);
    }
    store_own(doc, &level(scene, representation), &own)?;
    Ok(true)
}

/// One prompt spore's text evaluated for one part of the slot's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prompt {
    /// the prompt spore's id
    pub spore: String,
    /// the shot's id, `None` for the whole output
    pub part: Option<String>,
    pub text: String,
}

/// Why a prompt spore's text does not evaluate for one part of the slot's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptProblem {
    pub spore: String,
    pub part: Option<String>,
    pub problem: variables::Problem,
}

/// What the slot's prompts say: each prompt spore's text for each part, or why it does not evaluate. A run is refused
/// while `problems` holds any.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Prompts {
    pub made: Vec<Prompt>,
    pub problems: Vec<PromptProblem>,
}

/// The slot's prompts (#1177, MASTERS.md rule 6): every prompt spore of its canvas, its text read through the one text
/// engine for each shot of the slot's story scene – the shot's `{action}` and `{view}` from the slot's context, the use's
/// own values of the names the master declares. A story scene without shots evaluates once, for the whole output.
pub fn prompts(doc: &Value, chapter: &str, scene: &str, representation: &str) -> Result<Prompts, String> {
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Err("The slot has no canvas.".into());
    };
    let weave = authored(doc, chapter, scene, representation, &canvas, representation)?;
    prompts_in(doc, &Slot::new(chapter, scene, representation), &weave, None)
}

/// The canvas's own version a run records on its version (`MadeBy.version`): the stored document's, 1 for a shipped
/// canvas (`authoring::resolve`). The editor's run and the driver's run by hand both record it.
pub(crate) fn canvas_version(doc: &Value, scene: &str, representation: &str) -> Result<u32, String> {
    Ok(held(doc, scene, representation)?.map_or(1, |stored| stored.version))
}

/// `prompts` on an authored weave; `only` = one shot of the slot's story scene evaluates that shot's prompt alone (a
/// run for one shot needs only its own values, MASTERS.md rule 11), `None` every shot.
fn prompts_in(doc: &Value, slot: &Slot, weave: &Weave, only: Option<&str>) -> Result<Prompts, String> {
    let mut found = Prompts::default();
    let texts: Vec<(&str, &str)> = weave
        .spores
        .iter()
        .filter_map(|spore| builtin::prompt_text(spore).map(|text| (spore.id.as_str(), text)))
        .collect();
    if texts.is_empty() {
        return Ok(found);
    }
    let own = own_values(doc, &slot.scene, &slot.representation)?;
    let declared = declared(doc, &slot.scene, &slot.representation)?;
    let parts = part_contexts(doc, slot, only);
    for (spore, text) in texts {
        for (part, context) in &parts {
            match variables::evaluate(text, context, &own, &declared, part.as_deref()) {
                Ok(made) => found.made.push(Prompt { spore: spore.into(), part: part.clone(), text: made }),
                Err(problems) => found.problems.extend(problems.into_iter().map(|problem| PromptProblem {
                    spore: spore.into(),
                    part: part.clone(),
                    problem,
                })),
            }
        }
    }
    Ok(found)
}

/// The context values each part of the slot's output reads: one per shot of its story scene (`only` = that shot
/// alone), else one for the whole output.
fn part_contexts(doc: &Value, slot: &Slot, only: Option<&str>) -> Vec<(Option<String>, variables::ContextValues)> {
    let languages: Vec<String> = doc
        .get("languages")
        .and_then(Value::as_array)
        .map(|all| all.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    let here = wildcard::Context::slot(&slot.chapter, &slot.scene, &slot.representation);
    let shots = parts(doc, &slot.scene, &slot.representation);
    if shots.is_empty() {
        return vec![(None, here.variables(doc, &languages))];
    }
    shots.into_iter().filter(|shot| only.is_none_or(|only| shot.as_str() == only)).map(|shot| {
        let context = here.clone().for_shot(&shot).variables(doc, &languages);
        (Some(shot), context)
    }).collect()
}

/// One part's value of a name: the part (a shot's id, `None` for the whole output) and the value, if there is one.
pub type PartValue = (Option<String>, Option<String>);

/// What the Inspector beside a canvas shows on a prompt spore or a condition spore (MASTERS.md rules 6, 12; #1199): the
/// declared names its text reads, the parts a run evaluates (the story scene's shots, else `None` for the whole
/// output), the use's own values and this spore's problems. A condition also lists the names the slot gives, each with
/// its value per part, and says per part whether its expression holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SporeValues {
    /// the spore's label, as its card says it
    pub label: String,
    pub names: Vec<String>,
    pub parts: Vec<Option<String>>,
    pub own: variables::OwnValues,
    pub problems: Vec<PromptProblem>,
    /// a condition's names the slot gives, each with its value for each part
    pub given: Vec<(String, Vec<PartValue>)>,
    /// a condition's verdict for each part: `None` where its expression does not read
    pub holds: Vec<(Option<String>, Option<bool>)>,
}

/// The values of one prompt spore or condition spore of the slot's canvas; `None` when `spore` is neither.
pub fn spore_values(doc: &Value, chapter: &str, scene: &str, representation: &str, spore: &str) -> Result<Option<SporeValues>, String> {
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Ok(None);
    };
    let weave = authored(doc, chapter, scene, representation, &canvas, representation)?;
    let Some(found) = weave.spores.iter().find(|s| s.id == spore) else { return Ok(None) };
    if let Some(text) = builtin::condition_text(found) {
        return condition_values(doc, &Slot::new(chapter, scene, representation), (found.id.clone(), found.label.clone(), text));
    }
    let Some((label, text)) = builtin::prompt_text(found).map(|text| (found.label.clone(), text)) else {
        return Ok(None);
    };
    let declared = declared(doc, scene, representation)?;
    let names = variables::reads(text).into_iter().filter(|name| declared.contains(name)).collect();
    let shots = parts(doc, scene, representation);
    let parts = if shots.is_empty() { vec![None] } else { shots.into_iter().map(Some).collect() };
    let problems = prompts_in(doc, &Slot::new(chapter, scene, representation), &weave, None)?
        .problems
        .into_iter()
        .filter(|p| p.spore == spore)
        .collect();
    Ok(Some(SporeValues { label, names, parts, own: own_values(doc, scene, representation)?, problems, given: Vec::new(), holds: Vec::new() }))
}

/// A condition's values: every name it reads that the slot gives or the master declares, and its verdict per part.
fn condition_values(doc: &Value, slot: &Slot, (id, label, text): (String, String, &str)) -> Result<Option<SporeValues>, String> {
    let own = own_values(doc, &slot.scene, &slot.representation)?;
    let declared = declared(doc, &slot.scene, &slot.representation)?;
    let contexts = part_contexts(doc, slot, None);
    let reads = variables::condition_reads(text);
    let names = reads.iter().filter(|name| declared.contains(*name) && !variables::is_context(name)).cloned().collect();
    let given = reads
        .iter()
        .filter(|name| variables::is_context(name))
        .map(|name| (name.clone(), contexts.iter().map(|(part, context)| (part.clone(), context.get(name).cloned())).collect()))
        .collect();
    let (mut holds, mut problems) = (Vec::new(), Vec::new());
    for (part, context) in &contexts {
        match variables::holds(text, context, &own, &declared, part.as_deref()) {
            Ok(held) => holds.push((part.clone(), Some(held))),
            Err(found) => {
                holds.push((part.clone(), None));
                problems.extend(found.into_iter().map(|problem| PromptProblem { spore: id.clone(), part: part.clone(), problem }));
            }
        }
    }
    Ok(Some(SporeValues { label, names, parts: contexts.into_iter().map(|(part, _)| part).collect(), own, problems, given, holds }))
}

/// The version a result card's key (`result.<run>[.<take>]`) names, and the label of the spore that made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionRead {
    pub item: super::Item,
    /// what its card says it is: "Version 2", "Run 3, take 1"
    pub label: String,
    pub made_with: Option<String>,
}

/// The version a result card's key names on the slot's canvas; `None` for any other key.
pub fn version(doc: &Value, chapter: &str, scene: &str, representation: &str, key: &str) -> Result<Option<VersionRead>, String> {
    let Some(results) = results(doc, chapter, scene, representation)? else {
        return Ok(None);
    };
    let Some(super::canvas::Target::Item(id)) = results.target(key) else {
        return Ok(None);
    };
    let Some(item) = results.item(id).cloned() else {
        return Ok(None);
    };
    let made_with = match canvas(doc, scene, representation) {
        Some(canvas) => authored(doc, chapter, scene, representation, canvas, representation)?
            .spores
            .into_iter()
            .find(|spore| spore.id == item.producer)
            .map(|spore| spore.label),
        None => None,
    };
    Ok(Some(VersionRead { label: super::projection::label(&item), item, made_with }))
}
