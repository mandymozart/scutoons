//! A story slot's canvas results (#1114): the same results document a rig keeps per level in `rig.spore_results`
//! (rig.rs), stored on the chapter (`StoryChapter.spore_results`) under `<scene>/<representation>`,
//! or `<scene>/<representation>/slices/<index>/image` for a webtoon slice's picture.
//! The chapter draft is the truth: the story editor's one draft mechanism carries it like every chapter edit, so a
//! collaborator's pick lands with the usual save and reload. A weave is never stored – the canvas is projected from
//! the document and the results are laid over it (projection.rs). The authored spores and wires come from the
//! canvas the representation's `ref` names (`generator:<id>`): a stored canvas document in the chapter's
//! `canvases` map (`crate::authoring`, TRANSFORMS §6a) first, then the shipped canvases authored in code
//! (`crate::builtin`, TRANSFORMS §6).
use deck_space::story::{Based, Version};
use std::collections::HashSet;

use protocol::spore_network as sp;
use protocol::spore_network::{End, Level, Point, Scope, Weave};
use serde_json::Value;

use super::pick::{PickSpore, Rule};
use super::{edit::Command, Finish, Results, RunSpec, Take};
use crate::authoring::{self, Use};
use crate::builtin;

/// The slot's level inside the chapter: `<scene>/<representation>` names the one canvas of that slot – the results
/// map's key and the projected weave's context alike.
pub fn level(scene: &str, representation: &str) -> String {
    format!("{scene}/{representation}")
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

fn rep_of<'a>(doc: &'a Value, scene: &str, id: &str) -> Option<&'a Value> {
    let id = id.split_once("/slices/").map_or(id, |(rep, _)| rep);
    doc.get("scenes")?
        .as_array()?
        .iter()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(scene))?
        .get("representations")?
        .as_array()?
        .iter()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(id))
}

/// The slot's canvas: a representation's `ref`, or its inline webtoon picture's `image` for
/// `<representation>/slices/<zero-based index>/image`. Plain files show an empty level.
/// Slice results stay in the chapter's `spore_results`, not a separate webtoon draft.
pub fn canvas<'a>(doc: &'a Value, scene: &str, representation: &str) -> Option<&'a str> {
    let rep = rep_of(doc, scene, representation)?;
    let reference = if let Some((_, path)) = representation.split_once("/slices/") {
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

fn rep_mut<'a>(doc: &'a mut Value, scene: &str, id: &str) -> Option<&'a mut Value> {
    let id = id.split_once("/slices/").map_or(id, |(rep, _)| rep);
    doc.get_mut("scenes")?
        .as_array_mut()?
        .iter_mut()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(scene))?
        .get_mut("representations")?
        .as_array_mut()?
        .iter_mut()
        .find(|r| r.get("id").and_then(Value::as_str) == Some(id))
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

/// The slot's authored canvas only: the spores and threads of the canvas its `ref` names, no results laid over.
/// A stored canvas document (`canvases`) authors from itself; anything else asks the shipped canvases.
fn authored(
    doc: &Value,
    scene: &str,
    representation: &str,
    canvas: &str,
    label: &str,
) -> Result<Weave, String> {
    let mut weave = Weave {
        scope: Scope::Story,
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
    };
    let base = base(doc, scene, representation);
    match authoring::read(doc, canvas)? {
        Some(stored) => authoring::author(&mut weave, &stored, base.as_ref(), label),
        None => builtin::author(&mut weave, canvas, base.as_ref(), label),
    }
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
        Some(canvas) => authored(doc, scene, representation, canvas, label)?,
        None => Weave {
            scope: Scope::Story,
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
        },
    };
    if let Some(results) = read(doc, chapter, &weave.context)? {
        results.project_picker(&mut weave)?;
        results.project(&mut weave)?;
    }
    Ok(weave)
}

/// The most deliveries one chain of the canvas's own events may start on a use (#1151): as the event
/// graph's hop cap ends loops (`deck_events::graph::MAX_HOPS`), a listener wired to an event every run
/// of this canvas produces stops spinning here.
const MAX_EVENT_HOPS: u32 = 16;

/// A canvas's own event name as its Here start spore's kind (`canvas.failed` → `event:canvas:failed`).
fn event_kind(name: &str) -> String {
    format!("event:{}", name.replacen('.', ":", 1))
}

/// The slot a canvas use's run and delivery belong to: the chapter address and the scene and
/// representation naming the level.
struct Slot<'a> {
    chapter: &'a str,
    scene: &'a str,
    representation: &'a str,
}

impl Slot<'_> {
    fn level(&self) -> String {
        level(self.scene, self.representation)
    }
}

/// A canvas event spore's play on the slot's canvas (#1114): the thread the fired end starts names the
/// target – a pick's "Pick now" inlet takes the pick event, any other inlet starts the producer's run –
/// and the canvas's own events the run produces are delivered to the use's listeners (`deliver`).
/// `near` is the producer's bottom-left in canvas rems, as the canvas last measured it.
pub fn run(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    fire: &End,
    near: Point,
) -> Result<bool, String> {
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Err("The slot has no canvas to run.".into());
    };
    let weave = authored(doc, scene, representation, &canvas, representation)?;
    let to = weave
        .threads
        .iter()
        .find(|t| &t.from == fire)
        .map(|t| t.to.clone())
        .ok_or_else(|| "The event starts nothing on this canvas.".to_string())?;
    let slot = Slot { chapter, scene, representation };
    let produced = fire_at(doc, &slot, &canvas, &weave, &to, near)?;
    deliver(doc, &slot, &canvas, &weave, produced).map(|_| true)
}

/// One wire end an event reaches – the event spore's own play or a delivered event (#1151): the pick
/// spore's "Pick now" inlet delivers the pick event (the use's policy says the rule, `event_pick`),
/// any other inlet starts the wired producer's run. The canvas's own events this produces come back
/// for the caller's `deliver`.
fn fire_at(
    doc: &mut Value,
    slot: &Slot<'_>,
    canvas: &str,
    weave: &Weave,
    to: &End,
    near: Point,
) -> Result<Vec<&'static str>, String> {
    if to.port == super::pick::EVENT {
        let level = slot.level();
        let mut results = read(doc, slot.chapter, &level)?
            .unwrap_or_else(|| Results::new(owner(slot.chapter, &level)));
        let rule = results.policy().rule();
        if let Some(picker) = PickSpore::in_weave(weave, &to.spore, rule) {
            if results.event_pick(&picker).is_some() {
                record_based(doc, slot.scene, slot.representation, &results)?;
                store(doc, &level, &results)?;
                return Ok(vec!["canvas.picked"]);
            }
            // a pick event that picks nothing ends the delivery here
            return Ok(Vec::new());
        }
    }
    run_once(doc, slot, canvas, weave, to.spore.clone(), near)
}

/// One run of `producer` on the slot's canvas: the run's ticket at once and – the render backend is
/// still a stub – the failed, honestly marked version, the same chapter-draft save as every edit.
/// Returns the canvas's own events the run produced (TRANSFORMS §7): `canvas.started`, or
/// `canvas.refused` when the run is refused before it starts (a broken wire, an empty source –
/// refused, not failed), `canvas.failed` on the stub's finish; `canvas.succeeded` and
/// `canvas.picked` once real takes land and the pick moves.
fn run_once(
    doc: &mut Value,
    slot: &Slot<'_>,
    canvas: &str,
    weave: &Weave,
    producer: String,
    near: Point,
) -> Result<Vec<&'static str>, String> {
    let level = slot.level();
    let mut results = read(doc, slot.chapter, &level)?
        .unwrap_or_else(|| Results::new(owner(slot.chapter, &level)));
    let started = results
        .restart(Some(RunSpec {
            canvas: canvas.into(),
            version: 1,
            from: seen(doc, slot.scene, slot.representation),
            producer,
            near,
        }))
        .started;
    let Some(started) = started else {
        store(doc, &level, &results)?;
        return Ok(vec!["canvas.refused"]);
    };
    let picker = PickSpore::in_weave(weave, "pick", Rule::Latest).unwrap_or_default();
    let finished = results.finish(
        &started,
        vec![Take::Failed(builtin::NOT_WIRED.into())],
        &picker,
    );
    record_based(doc, slot.scene, slot.representation, &results)?;
    store(doc, &level, &results)?;
    let mut produced = vec!["canvas.started"];
    match finished {
        Finish::Finished { picked, .. } => {
            produced.push("canvas.succeeded");
            if picked.is_some() {
                produced.push("canvas.picked");
            }
        }
        _ => produced.push("canvas.failed"),
    }
    Ok(produced)
}

/// The canvas's own events delivered to the use's weave (TRANSFORMS §7, #1151): every Here start
/// spore (`event:canvas:<name>`) listening to a produced event fires its wires through `fire_at`, and
/// what those runs produce is delivered the same way. A chain ends at `MAX_EVENT_HOPS`; `first` is
/// what the run the caller just made produced.
fn deliver(
    doc: &mut Value,
    slot: &Slot<'_>,
    canvas: &str,
    weave: &Weave,
    first: Vec<&'static str>,
) -> Result<(), String> {
    let mut queue = first;
    let mut hops = 0u32;
    while let Some(name) = queue.pop() {
        let kind = event_kind(name);
        let targets: Vec<End> = weave
            .spores
            .iter()
            .filter(|spore| spore.kind == kind)
            .filter_map(|spore| {
                crate::weave::event_outlet(spore).map(|port| End {
                    spore: spore.id.clone(),
                    port: port.id.clone(),
                })
            })
            .flat_map(|fire| {
                weave
                    .threads
                    .iter()
                    .filter(move |thread| thread.from == fire)
                    .map(|thread| thread.to.clone())
            })
            .collect();
        if targets.is_empty() {
            continue;
        }
        hops += 1;
        if hops > MAX_EVENT_HOPS {
            break;
        }
        for to in targets {
            // the producer's hand-placed point when the canvas has one (the play's own run takes
            // the measured one); a delivered run's versions land at the origin corner else
            let near = weave
                .canvas
                .as_ref()
                .and_then(|doc| doc.placed.as_ref())
                .and_then(|placed| placed.get(&to.spore))
                .cloned()
                .unwrap_or(Point { x: 0.0, y: 0.0 });
            queue.extend(fire_at(doc, slot, canvas, weave, &to, near)?);
        }
    }
    Ok(())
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
    // a version picked is one of the canvas's own events (§7): the Here listeners fire
    if picked.is_some() && picked != before {
        if let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) {
            let weave = authored(doc, scene, representation, &canvas, representation)?;
            deliver(
                doc,
                &Slot { chapter, scene, representation },
                &canvas,
                &weave,
                vec!["canvas.picked"],
            )?;
        }
    }
    Ok(true)
}

/// One canvas command on the slot's stored canvas (move, add, remove spores, wires): written back into
/// the chapter's `canvases` map, `version` bumped, as `authoring::edit` says. The stored canvas's home
/// must be this slot (§6a.2); an instance – or a shipped canvas that is never stored – is refused with
/// "Clone it first" (`edit::CLONE_FIRST`): the caller offers `clone_for_slot`. `true` = changed.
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
    let Some(mut stored) = authoring::read(doc, &canvas)? else {
        // a canvas that is never stored – the shipped ones – is always an instance
        return Err(authoring::edit::CLONE_FIRST.into());
    };
    // the authored weave for the socket checks: the stored weave, the slot's own source injected
    let check = authored(doc, scene, representation, &canvas, representation)?;
    if !stored.edit(&owner(chapter, &level), &check, command)? {
        return Ok(false);
    }
    authoring::store(doc, &stored)?;
    Ok(true)
}

/// What the canvas float shows over the use (§6a.3): "Instance of <name>" while the slot shares the
/// weave, "clone of <name> v<version>" on a clone's note; none on a canvas at home without one.
pub fn canvas_label(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<String>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(None);
    };
    let resolved = authoring::resolve(
        doc,
        canvas,
        base(doc, scene, representation).as_ref(),
        representation,
    )?;
    let slot = owner(chapter, &level(scene, representation));
    Ok(match (resolved.use_at(&slot), &resolved.clone_of) {
        (Use::Instance, _) => Some(format!("Instance of {}", resolved.name)),
        (_, Some(of)) => Some(format!("clone of {} v{}", of.name, of.version)),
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
/// canvas's home is this slot (it may change the weave), `Use::Instance` when it shares it locked –
/// "Clone it first". `None` when the slot's `ref` names no canvas.
pub fn canvas_use(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
) -> Result<Option<Use>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(None);
    };
    let slot = owner(chapter, &level(scene, representation));
    match authoring::read(doc, canvas)? {
        Some(stored) => Ok(Some(stored.use_at(&slot))),
        None if builtin::ships(canvas) => Ok(Some(Use::Instance)),
        None => Ok(None),
    }
}

/// Use a canvas as the slot's instance (§6a.1, the default a pick gives): the slot's `ref` names the
/// same `generator:<id>`, the weave stays shared and locked. `true` = the document changed.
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
    let changed = point_at(rep, representation, canvas)?;
    // a canvas back in use is no longer put away (§6)
    if changed {
        if let Some(mut stored) = authoring::read(doc, canvas)? {
            if stored.archived {
                stored.archived = false;
                authoring::store(doc, &stored)?;
            }
        }
    }
    Ok(changed)
}

/// Clone the slot's canvas for the slot (§6a.1: "Clone it first"; §6a.3: the clone is named after
/// its slot and carries "clone of" as a note): the authored weave copied – never the source, the
/// runs, the versions or the pick – stored in the chapter's `canvases` under a collision-safe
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
    let source = authoring::resolve(
        doc,
        &canvas,
        base(doc, scene, representation).as_ref(),
        representation,
    )?;
    let name = authoring::free_name(doc, representation);
    let id = authoring::free_id(doc, representation);
    let home = owner(chapter, &level(scene, representation));
    let clone = authoring::clone(&source, &name, &id, &home)?;
    authoring::store(doc, &clone)?;
    let rep = rep_of_mut(doc, scene, representation).ok_or("The slot is no representation of this scene.")?;
    point_at(rep, representation, &clone.id)?;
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
        spores,
        threads,
        stubs: Vec::new(),
        layout: None,
    };
    authoring::store(doc, &stored)?;
    let rep = rep_of_mut(doc, scene, representation).ok_or("The slot is no representation of this scene.")?;
    point_at(rep, representation, &id)?;
    Ok(Some(id))
}

/// The kind word the canvas's required output yields, for the Library pick's "what fits" (§6): the
/// carried kind of the output spore's inlet ("video", "still"), else its signal's ("audio").
/// `None` when the canvas carries no output spore; an error when `canvas` names no canvas at all.
pub fn canvas_output(doc: &Value, canvas: &str) -> Result<Option<String>, String> {
    let doc = authoring::resolve(doc, canvas, None, canvas)?;
    let output = doc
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
    Ok(output.map(|item| {
        item.kinds
            .as_ref()
            .and_then(|kinds| kinds.first())
            .map_or_else(|| item.signal.as_str().to_string(), |k| k.as_str().to_string())
    }))
}

fn rep_of_mut<'a>(doc: &'a mut Value, scene: &str, id: &str) -> Option<&'a mut Value> {
    let id = id.split_once("/slices/").map_or(id, |(rep, _)| rep);
    doc.get_mut("scenes")?
        .as_array_mut()?
        .iter_mut()
        .find(|s| s.get("id").and_then(Value::as_str) == Some(scene))?
        .get_mut("representations")?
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

/// Point the slot at `canvas` (a representation's `ref`, or a webtoon slice's `image` for
/// `<rep>/slices/<index>/image`, #1114): `true` = the document changed. `rep` is the slot's
/// representation (the slice's parent), as `rep_of_mut` resolves it.
fn point_at(rep: &mut Value, representation: &str, canvas: &str) -> Result<bool, String> {
    if let Some((_, index)) = slice_index(representation) {
        let slice = rep
            .get_mut("slices")
            .and_then(Value::as_array_mut)
            .and_then(|slices| slices.get_mut(index))
            .ok_or_else(|| format!("The webtoon has no slice {index}."))?;
        if slice.get("image").and_then(Value::as_str) == Some(canvas) {
            return Ok(false);
        }
        slice["image"] = Value::String(canvas.into());
        return Ok(true);
    }
    if rep.get("ref").and_then(Value::as_str) == Some(canvas) {
        return Ok(false);
    }
    rep["ref"] = Value::String(canvas.into());
    Ok(true)
}

/// The stored canvases no slot references (TRANSFORMS §6: "orphans stay, archive or delete on
/// demand"): the chapter's `canvases` keys minus every representation's `ref` and every webtoon
/// slice's `image`.
pub fn orphans(doc: &Value) -> Vec<String> {
    let mut used = HashSet::new();
    for scene in doc.get("scenes").and_then(Value::as_array).into_iter().flatten() {
        for rep in scene.get("representations").and_then(Value::as_array).into_iter().flatten() {
            if let Some(reference) = rep.get("ref").and_then(Value::as_str) {
                used.insert(reference.to_string());
            }
            for slice in rep.get("slices").and_then(Value::as_array).into_iter().flatten() {
                if let Some(image) = slice.get("image").and_then(Value::as_str) {
                    used.insert(image.to_string());
                }
            }
        }
    }
    doc.get("canvases")
        .and_then(Value::as_object)
        .map(|map| {
            map.keys()
                .filter(|id| !used.contains(*id))
                .cloned()
                .collect()
        })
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
