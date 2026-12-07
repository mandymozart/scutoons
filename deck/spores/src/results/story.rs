//! A story slot's canvas results (#1114): the same results document a rig keeps per level in `rig.spore_results`
//! (rig.rs), stored on the chapter (`StoryChapter.spore_results`) under the slot's level `<scene>/<representation>`.
//! The chapter draft is the truth: the story editor's one draft mechanism carries it like every chapter edit, so a
//! collaborator's pick lands with the usual save and reload. A weave is never stored – the canvas is projected from
//! the document and the results are laid over it (projection.rs); the authored spores and wires of a slot's canvas
//! come with the Library's "Weave" (TRANSFORMS §6, a later unit of #1114).
use protocol::spore_network::{Level, Scope, Weave};
use serde_json::Value;

use super::{edit::Command, Results};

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

/// The slot's one canvas: an empty authored level of the `story` scope (the authored spores and wires come with the
/// Library's Weave) with the pick card and the slot's version items projected over it. `chapter` is the chapter's
/// address (`chapter:<toon>:<n>`), `label` what the breadcrumb shows for the level.
pub fn project(
    doc: &Value,
    chapter: &str,
    scene: &str,
    representation: &str,
    label: &str,
) -> Result<Weave, String> {
    let level = level(scene, representation);
    let mut weave = Weave {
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
    };
    if let Some(results) = read(doc, chapter, &weave.context)? {
        results.project_picker(&mut weave)?;
        results.project(&mut weave)?;
    }
    Ok(weave)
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
    // Keep the stored text's key order stable across equivalent edits, as the rig path does.
    let mut document = serde_json::to_value(&results).map_err(|why| why.to_string())?;
    document.sort_all_objects();
    let map = doc
        .as_object_mut()
        .ok_or("The chapter document is no object.")?
        .entry("spore_results")
        .or_insert_with(|| Value::Object(Default::default()));
    map.as_object_mut()
        .ok_or("The chapter's spore_results is no object.")?
        .insert(level, Value::String(document.to_string()));
    Ok(true)
}
