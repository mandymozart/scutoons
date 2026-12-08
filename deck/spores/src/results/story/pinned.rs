//! An instance's pin on its master's version (#1179, MASTERS.md rule 3): a slot that takes a stored master keeps the
//! `Pin` of the version it took beside its address, as a scene's placements do (#1143). The version's document is kept
//! in the chapter's `canvases` under the pin's selector (`generator:<id>@<version>`), so the slot reads it without the
//! catalog and another slot may stand on another version. A master saved again changes nothing here: `standing` says
//! that a newer version exists and `move_pin` takes it, on a deliberate pick only. The entries are scene-content's
//! `placements`; the server keeps every version a chapter pins and refuses to publish one that is missing.
use std::collections::BTreeSet;

use deck_space::masters::{self, Pinned, KIND};
use deck_space::placement_edit::{self, Candidate, Entries};
use deck_space::rig::content::Pin;
use serde_json::Value;

use super::{base, canvas, level, point_at, rep_of, rep_of_mut, reset_use, shot_slot, slice_index, slots};
use crate::authoring::{self, CanvasDoc, CANVASES, LIBRARY};
use crate::builtin;

/// the field beside a slot's address (`ref`, a slice's `image`, a shot's `asset`)
pub(super) const PIN: &str = "pin";

/// The master's version the slot's instance took; `None` on a slot without a canvas, on the slot's own canvas and on
/// an instance of a canvas that has no catalog version (a shipped one, another slot's, a draft). A pin left beside a file
/// says nothing. One that names another canvas is refused.
pub fn pin(doc: &Value, scene: &str, representation: &str) -> Result<Option<Pin>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(None);
    };
    let place = rep_of(doc, scene, representation).and_then(|rep| match slice_index(representation) {
        Some((_, index)) if shot_slot(representation).is_none() => rep.get("slices")?.get(index),
        _ => Some(rep),
    });
    let Some(stored) = place.and_then(|place| place.get(PIN)).filter(|pin| !pin.is_null()) else {
        return Ok(None);
    };
    let pin: Pin = serde_json::from_value(stored.clone()).map_err(|why| format!("The slot's pin is broken: {why}"))?;
    if masters::master_id(canvas) != Some(pin.id.as_str()) || !pin.exact() {
        return Err(format!("The slot's pin {} is no version of {canvas}.", pin.selector(KIND)));
    }
    Ok(Some(pin))
}

/// The document the chapter holds for the slot's canvas: its master at the pinned version, else the canvas under its
/// address. `None` = a shipped canvas, or none. A pinned version the chapter does not hold is refused, never read from
/// another one.
pub(super) fn held(doc: &Value, scene: &str, representation: &str) -> Result<Option<CanvasDoc>, String> {
    let Some(canvas) = canvas(doc, scene, representation) else {
        return Ok(None);
    };
    let Some(pin) = pin(doc, scene, representation)? else {
        return authoring::read(doc, canvas);
    };
    let key = pin.selector(KIND);
    authoring::read_at(doc, &key, canvas)?.map(Some).ok_or_else(|| format!("{key} is missing: the chapter does not hold the version this slot is pinned to."))
}

/// The canvas the slot stands on, nothing of the use laid over it: the pinned document of an instance, the chapter's
/// own canvas, or a shipped one. `None` when the slot's address names no canvas.
pub fn master(doc: &Value, scene: &str, representation: &str) -> Result<Option<CanvasDoc>, String> {
    if let Some(held) = held(doc, scene, representation)? {
        return Ok(Some(held));
    }
    match canvas(doc, scene, representation) {
        Some(canvas) if builtin::ships(canvas) => {
            authoring::resolve(doc, canvas, base(doc, scene, representation).as_ref(), representation).map(Some)
        }
        _ => Ok(None),
    }
}

/// `master`, refused when `canvas` (the slot's address) names none.
pub(super) fn master_of(doc: &Value, scene: &str, representation: &str, canvas: &str) -> Result<CanvasDoc, String> {
    master(doc, scene, representation)?.ok_or_else(|| format!("{canvas} is no canvas."))
}

/// What to ask scene-content for before `standing` or `update`: each pinned master's newest version and the pinned one.
pub fn selectors(doc: &Value) -> Vec<String> {
    let pins = slots(doc).into_iter().filter_map(|(scene, representation)| pin(doc, &scene, &representation).ok().flatten());
    pins.flat_map(|pin| [format!("{KIND}:{}", pin.id), pin.selector(KIND)]).collect::<BTreeSet<_>>().into_iter().collect()
}

/// How the slot's instance stands to its master in `entries` (asked with `selectors`): on the newest version, on an
/// older one with the newest named, or its master is gone. `None` = the slot has no pin.
pub fn standing(doc: &Value, scene: &str, representation: &str, entries: &Entries) -> Result<Option<Pinned>, String> {
    Ok(pin(doc, scene, representation)?.map(|pin| {
        let newest = entries.get(&format!("{KIND}:{}", pin.id)).and_then(placement_edit::pin_of);
        masters::pinned(&pin, newest.as_ref())
    }))
}

/// The newer version the slot may take and what differs (#1143's "Update to newest"); its `entry` goes to `move_pin`.
pub fn update(doc: &Value, scene: &str, representation: &str, entries: &Entries) -> Result<Option<Candidate>, String> {
    Ok(pin(doc, scene, representation)?.and_then(|pin| placement_edit::candidate(KIND, &pin.id, Some(&pin), entries)))
}

/// A published master out of its scene-content entry: the pin an instance takes and the document at that version.
pub fn version(placement: &Value) -> Result<(Pin, CanvasDoc), String> {
    let found = placement_edit::pin_of(placement).ok_or("The master's entry names no version.")?;
    let address = format!("{KIND}:{}", found.id);
    let pin = masters::pin(&address, &found.version, found.bundle_version.as_deref())?;
    let data = placement.get("data").cloned().unwrap_or_default();
    let master: CanvasDoc = serde_json::from_value(data).map_err(|why| format!("{address} is no readable canvas: {why}"))?;
    if master.id != address || master.home != LIBRARY {
        return Err(format!("{address} is no master: it is {} with the home {}.", master.id, master.home));
    }
    Ok((pin, master))
}

/// whether the slot is an instance of the Library master `address` already, pinned or not
fn follows(doc: &Value, scene: &str, representation: &str, address: &str) -> bool {
    canvas(doc, scene, representation) == Some(address)
        && (matches!(pin(doc, scene, representation), Ok(Some(_)))
            || matches!(held(doc, scene, representation), Ok(Some(held)) if held.home == LIBRARY))
}

/// The version kept in the chapter and the slot pointed at it; the copies no slot is pinned to go.
fn set(doc: &mut Value, scene: &str, representation: &str, pin: &Pin, master: &CanvasDoc) -> Result<bool, String> {
    let key = pin.selector(KIND);
    let mut next = doc.clone();
    authoring::store_at(&mut next, &key, master)?;
    // the stored document passes the same checks every read makes
    authoring::read_at(&next, &key, &master.id)?;
    let rep = rep_of_mut(&mut next, scene, representation).ok_or("The slot is no representation of this scene.")?;
    point_at(rep, representation, &master.id, Some(pin))?;
    prune(&mut next);
    let changed = next != *doc;
    *doc = next;
    Ok(changed)
}

/// A published master picked as the slot's instance: the slot names it and is pinned to the version taken. Picked again
/// on a slot that follows it already, the pin moves (`move_pin`). `true` = the document changed.
pub fn take_version(doc: &mut Value, scene: &str, representation: &str, placement: &Value) -> Result<bool, String> {
    let (pin, master) = version(placement)?;
    if follows(doc, scene, representation, &master.id) {
        return set(doc, scene, representation, &pin, &master);
    }
    let mut next = doc.clone();
    let changed = set(&mut next, scene, representation, &pin, &master)?;
    reset_use(&mut next, &level(scene, representation))?;
    *doc = next;
    Ok(changed)
}

/// Move the slot's pin to the version `placement` is, on a deliberate pick (rule 3): its overwrites, additions, own
/// values, versions and pick stay. An instance without a pin is pinned by it. Refused on a slot that is no instance of
/// this master. `true` = the document changed.
pub fn move_pin(doc: &mut Value, scene: &str, representation: &str, placement: &Value) -> Result<bool, String> {
    let (pin, master) = version(placement)?;
    if !follows(doc, scene, representation, &master.id) {
        return Err(format!("The slot is no instance of {}.", master.id));
    }
    set(doc, scene, representation, &pin, &master)
}

/// Drop the master versions no slot is pinned to: the catalog keeps them.
pub(super) fn prune(doc: &mut Value) {
    let used: BTreeSet<String> = slots(doc)
        .into_iter()
        .filter_map(|(scene, representation)| pin(doc, &scene, &representation).ok().flatten())
        .map(|pin| pin.selector(KIND))
        .collect();
    if let Some(map) = doc.get_mut(CANVASES).and_then(Value::as_object_mut) {
        map.retain(|key, _| !key.contains('@') || used.contains(key));
    }
}
