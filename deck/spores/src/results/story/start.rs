//! A new slot starts as an instance of the nearest master for its kind (#1179 unit 4, MASTERS.md rule 4, decision 5):
//! the bundles the universe, the toon and the chapter use name, nearest first, which master a slot of each kind starts
//! with (`masters::start`). A slot that holds nothing yet takes that master's newest published version as its instance,
//! pinned to it, as a pick from the Library does (`pinned::take_version`). A master the platform ships has no catalog
//! version: the slot points at its address versionless (`start_shipped`), as a shipped canvas is used anywhere. Without a
//! start master it stays empty, and a slot that holds a canvas or a file is never touched.
use deck_space::masters::{self, Bundle, Uses};
use serde_json::Value;

use super::{base, output_of, pinned, rep_of, shot_slot, slice_index, use_as_instance};
use crate::{authoring, builtin};

/// The kind word of what the slot takes, the word its canvas's output must yield (`scene`, `video`, `still`, `audio`):
/// the key of a bundle's starts. `None` = the slot takes no canvas (a script) or is no slot of this scene.
pub fn takes(doc: &Value, scene: &str, representation: &str) -> Option<&'static str> {
    let rep = rep_of(doc, scene, representation)?;
    if shot_slot(representation).is_some() {
        return Some("still");
    }
    let kind = rep.get("kind")?.as_str()?;
    match (slice_index(representation), kind) {
        (Some(_), "webtoon") => Some("still"),
        (Some(_), _) => None,
        (None, "scene") => Some("scene"),
        (None, "video") => Some("video"),
        (None, "still" | "sketch") => Some("still"),
        (None, "song") => Some("audio"),
        _ => None,
    }
}

/// Whether the slot holds nothing yet: no canvas and no file where its address stands (a representation's `ref`, a
/// slice's `image`, a shot's `asset`).
pub fn holds_nothing(doc: &Value, scene: &str, representation: &str) -> bool {
    let Some(rep) = rep_of(doc, scene, representation) else { return false };
    let place = match slice_index(representation) {
        _ if shot_slot(representation).is_some() => rep.get("asset"),
        Some((_, index)) => rep.get("slices").and_then(|slices| slices.get(index)).and_then(|slice| slice.get("image")),
        None => rep.get("ref"),
    };
    place.and_then(Value::as_str).is_none_or(|address| address.trim().is_empty())
}

/// The bundles the chapter itself adds and leaves out (`bundles`).
pub fn chapter_uses(doc: &Value) -> Result<Uses, String> {
    doc.get("bundles").map_or(Ok(Uses::default()), |uses| serde_json::from_value(uses.clone()).map_err(|why| format!("The chapter's bundles: {why}")))
}

/// The master a new slot starts with, and its bundle: the nearest bundle in use (`parents` = the universe's uses, then
/// the toon's; the chapter's own come from `doc`) that names a start for the slot's kind. `None` = the slot holds
/// something already, takes no canvas, or no bundle in use has a start for it.
pub fn master_for(doc: &Value, scene: &str, representation: &str, bundles: &[Bundle], parents: &[&Uses]) -> Result<Option<(String, String)>, String> {
    let Some(kind) = takes(doc, scene, representation).filter(|_| holds_nothing(doc, scene, representation)) else { return Ok(None) };
    let chapter = chapter_uses(doc)?;
    let levels: Vec<&Uses> = parents.iter().copied().chain([&chapter]).collect();
    Ok(masters::start(bundles, &levels, kind).map(|(bundle, master)| (bundle.id.clone(), master.to_string())))
}

/// The slot starts as an instance of the master `placement` holds (its newest published version, scene-content's entry),
/// pinned to that version. Only a slot that holds nothing starts; `false` = it holds something and is left as it is.
/// Refused when the master's output is not what the slot takes.
pub fn start(doc: &mut Value, chapter: &str, scene: &str, representation: &str, placement: &Value) -> Result<bool, String> {
    let Some(kind) = takes(doc, scene, representation) else {
        return Err("The slot takes no canvas.".into());
    };
    if !holds_nothing(doc, scene, representation) {
        return Ok(false);
    }
    let (_, master) = pinned::version(placement)?;
    match output_of(&master) {
        Some(output) if output == kind => {}
        output => return Err(format!("{} makes {}, the slot takes {kind}.", master.name, output.as_deref().unwrap_or("nothing"))),
    }
    pinned::take_version(doc, chapter, scene, representation, placement)
}

/// The slot starts on the platform's shipped master `address` (`generator:<id>`), versionless: the deck carries that
/// canvas, so no published version is pinned and no copy is stored in the chapter. Only a slot that holds nothing
/// starts; `false` = it holds something and is left as it is. Refused when the master's output is not what the slot takes.
pub fn start_shipped(doc: &mut Value, scene: &str, representation: &str, address: &str) -> Result<bool, String> {
    let Some(kind) = takes(doc, scene, representation) else {
        return Err("The slot takes no canvas.".into());
    };
    if !holds_nothing(doc, scene, representation) {
        return Ok(false);
    }
    if !builtin::ships(address) {
        return Err(format!("{address} is no shipped master."));
    }
    let master = authoring::resolve(doc, address, base(doc, scene, representation).as_ref(), representation)?;
    match output_of(&master) {
        Some(output) if output == kind => {}
        output => return Err(format!("{} makes {}, the slot takes {kind}.", master.name, output.as_deref().unwrap_or("nothing"))),
    }
    use_as_instance(doc, scene, representation, address)
}
