//! A story slot's canvas results (#1114): the same results document a rig keeps per level in `rig.spore_results`
//! (rig.rs), stored on the chapter (`StoryChapter.spore_results`) under `<scene>/<representation>`,
//! or `<scene>/<representation>/slices/<index>/image` for a webtoon slice's picture.
//! The chapter draft is the truth: the story editor's one draft mechanism carries it like every chapter edit, so a
//! collaborator's pick lands with the usual save and reload. A weave is never stored – the canvas is projected from
//! the document and the results are laid over it (projection.rs). The authored spores and wires come from the
//! canvas the representation's `ref` names (`generator:<id>`): the shipped canvases are authored in code
//! (`crate::builtin`, TRANSFORMS §6); stored canvas documents are a later unit.
use protocol::spore_network::{End, Level, Point, Scope, Weave};
use serde_json::Value;

use super::pick::{PickSpore, Rule};
use super::{edit::Command, Results, RunSpec, Take};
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
fn authored(doc: &Value, scene: &str, representation: &str, canvas: &str, label: &str) -> Weave {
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
    builtin::author(&mut weave, canvas, base(doc, scene, representation).as_ref(), label);
    weave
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
        Some(canvas) => authored(doc, scene, representation, canvas, label),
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

/// A canvas event spore's play on the slot's canvas (#1114): the thread the fired end starts names the producer,
/// and the results take the run's ticket at once – the same save as every chapter edit. The render backend is not
/// wired yet, so the run finishes as a failed version marked `builtin::NOT_WIRED` until the run wiring lands.
/// `near` is the producer's bottom-left in canvas rems, as the canvas last measured it.
pub fn run(
    doc: &mut Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    fire: &End,
    near: Point,
) -> Result<bool, String> {
    let level = level(scene, representation);
    let Some(canvas) = canvas(doc, scene, representation).map(str::to_string) else {
        return Err("The slot has no canvas to run.".into());
    };
    let weave = authored(doc, scene, representation, &canvas, representation);
    let producer = weave
        .threads
        .iter()
        .find(|t| &t.from == fire)
        .map(|t| t.to.spore.clone())
        .ok_or_else(|| "The event starts nothing on this canvas.".to_string())?;
    let mut results = read(doc, chapter, &level)?.unwrap_or_else(|| Results::new(owner(chapter, &level)));
    let started = results
        .restart(Some(RunSpec {
            canvas,
            version: 1,
            from: seen(doc, scene, representation),
            producer: producer.clone(),
            near,
        }))
        .started
        .ok_or_else(|| "The run did not start.".to_string())?;
    let picker =
        PickSpore::in_weave(&weave, "pick", Rule::Latest).unwrap_or_default();
    let _ = results.finish(
        &started,
        vec![Take::Failed(builtin::NOT_WIRED.into())],
        &picker,
    );
    store(doc, &level, &results)?;
    Ok(true)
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
    if !results.apply_command(command) {
        return Ok(false);
    }
    store(doc, &level, &results)?;
    Ok(true)
}
