//! An instance's pin on its master's version (#1179, MASTERS.md rule 3): a slot that takes a stored master keeps the
//! `Pin` of the version it took beside its address, as a scene's placements do (#1143). The version's document is kept
//! in the chapter's `canvases` under the pin's selector (`generator:<id>@<version>`), so the slot reads it without the
//! catalog and another slot may stand on another version. A master saved again changes nothing here: `standing` and
//! `update` say that a newer version exists, `review` lists what the master changed (#1180, the review a variant has for
//! its base) and `close_review` moves the pin. A master's unpublished draft has no version, so its instance has no pin
//! until the master is published: `update` then offers that version. The entries are scene-content's
//! `placements`; the server keeps every version a chapter pins and refuses to publish one that is missing.
use std::collections::BTreeSet;

use deck_space::masters::{self, Pinned, KIND};
use deck_space::placement_edit::{self, Entries};
use deck_space::rig::content::Pin;
use serde_json::Value;

use super::{base, canvas, level, own_values, owner, point_at, read, rep_of, rep_of_mut, reset_use, shot_slot, slice_index, slots, store};
use super::super::Results;
use crate::authoring::review::{self, Answers, Change, Fate};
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

/// The key the slot's canvas is kept under in the chapter: the pinned version's selector, else its address.
pub(super) fn stands_on(doc: &Value, scene: &str, representation: &str) -> Result<Option<String>, String> {
    let address = canvas(doc, scene, representation);
    Ok(pin(doc, scene, representation)?.map(|pin| pin.selector(KIND)).or(address.map(str::to_string)))
}

/// The Library master the slot is an instance of, pinned or on its draft: its address.
fn followed(doc: &Value, scene: &str, representation: &str) -> Option<String> {
    let address = canvas(doc, scene, representation)?;
    follows(doc, scene, representation, address).then(|| address.to_string())
}

/// What to ask scene-content for before `standing` or `update`: the newest version of each master a slot follows.
pub fn selectors(doc: &Value) -> Vec<String> {
    slots(doc).into_iter().filter_map(|(scene, representation)| followed(doc, &scene, &representation)).collect::<BTreeSet<_>>().into_iter().collect()
}

/// How the slot's instance stands to its master in `entries` (asked with `selectors`): on the newest version, on an
/// older one with the newest named, or its master is gone. `None` = the slot has no pin.
pub fn standing(doc: &Value, scene: &str, representation: &str, entries: &Entries) -> Result<Option<Pinned>, String> {
    Ok(pin(doc, scene, representation)?.map(|pin| {
        let newest = entries.get(&format!("{KIND}:{}", pin.id)).and_then(placement_edit::pin_of);
        masters::pinned(&pin, newest.as_ref())
    }))
}

/// The version of its master the slot may take: its scene-content entry, for `review` and `close_review`. `first`: the
/// slot stands on the master's draft and gets its first pin.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub placement: Value,
    pub first: bool,
}

/// The newer version the slot may take; on a master's draft the published one, unless that is older than the draft.
pub fn update(doc: &Value, scene: &str, representation: &str, entries: &Entries) -> Result<Option<Update>, String> {
    let Some(address) = followed(doc, scene, representation) else { return Ok(None) };
    let Some(placement) = entries.get(&address) else { return Ok(None) };
    let first = match standing(doc, scene, representation, entries)? {
        Some(Pinned::Older { .. }) => false,
        Some(_) => return Ok(None),
        None => {
            let (_, published) = version(placement)?;
            if held(doc, scene, representation)?.is_some_and(|draft| draft.version > published.version) {
                return Ok(None);
            }
            true
        }
    };
    Ok(Some(Update { placement: placement.clone(), first }))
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
        && !builtin::ships(address)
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

/// What an instance is asked before it takes another version of its master: the master's name, its version's change
/// count there, the changes with their answers so far, and the own values set here whose names it then no longer reads
/// (they are kept). `problem`: why it cannot close as answered so far.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Review {
    pub name: String,
    pub version: u32,
    pub changes: Vec<Change>,
    pub dropped: Vec<String>,
    pub problem: Option<String>,
}

impl Review {
    pub fn waits(&self) -> bool {
        self.changes.iter().any(|change| change.fate == Fate::Waiting)
    }
}

/// The review and what the use lays over the version once it closes as answered.
fn reviewed(doc: &Value, scene: &str, representation: &str, master: &CanvasDoc, answers: &Answers) -> Result<(Review, authoring::Over), String> {
    let own = super::use_over(doc, &level(scene, representation), &master.id)?;
    let mut review = Review { name: master.name.clone(), version: master.version, changes: Vec::new(), dropped: Vec::new(), problem: None };
    // a pinned version the chapter lost has nothing to compare: the slot takes the one at hand
    let Ok(Some(stands_on)) = held(doc, scene, representation) else { return Ok((review, own)) };
    review.changes = review::changes(&stands_on, master, &own, answers)?;
    let next = match review::settle(&stands_on, master, &own, &review.changes) {
        Ok(next) => next,
        Err(why) => {
            review.problem = Some(why);
            return Ok((review, own));
        }
    };
    let declared = authoring::overlaid(master, &next)?.variables;
    review.dropped = own_values(doc, scene, representation)?.0.keys().filter(|name| !declared.contains(*name)).cloned().collect();
    Ok((review, next))
}

/// The review in front of the version `placement` is (MASTERS.md rule 3, U8); `None` on a slot that is no instance of
/// this master, or is pinned to this version with nothing left out.
pub fn review(doc: &Value, scene: &str, representation: &str, placement: &Value, answers: &Answers) -> Result<Option<Review>, String> {
    let (to, master) = version(placement)?;
    if !follows(doc, scene, representation, &master.id) {
        return Ok(None);
    }
    let (review, _) = reviewed(doc, scene, representation, &master, answers)?;
    let there = pin(doc, scene, representation)?.is_some_and(|pin| pin.version == to.version);
    Ok((!there || !review.changes.is_empty()).then_some(review))
}

/// The review closed: each change taken or left as answered, what is left laid over the new version by the use, and the
/// pin moved. Own values, additions, versions and pick stay. Refused while a change waits and on a slot that is no
/// instance of this master. `true` = the document changed.
pub fn close_review(doc: &mut Value, chapter: &str, scene: &str, representation: &str, placement: &Value, answers: &Answers) -> Result<bool, String> {
    let (pin, master) = version(placement)?;
    if !follows(doc, scene, representation, &master.id) {
        return Err(format!("The slot is no instance of {}.", master.id));
    }
    let (review, own) = reviewed(doc, scene, representation, &master, answers)?;
    if let Some(why) = review.problem {
        return Err(why);
    }
    if review.waits() {
        let waiting: Vec<&str> = review.changes.iter().filter(|c| c.fate == Fate::Waiting).map(|c| c.label.as_str()).collect();
        return Err(format!("{} v{} changed what this instance follows: take or leave {}.", master.name, master.version, waiting.join("; ")));
    }
    let mut next = doc.clone();
    set(&mut next, scene, representation, &pin, &master)?;
    let level = level(scene, representation);
    if super::use_over(doc, &level, &master.id)? != own {
        let mut results = read(doc, chapter, &level)?.unwrap_or_else(|| Results::new(owner(chapter, &level)));
        results.set_over(&master.id, own);
        store(&mut next, &level, &results)?;
    }
    let changed = next != *doc;
    *doc = next;
    Ok(changed)
}

/// A published master picked as the slot's instance: the slot names it and is pinned to the version taken. Picked again
/// on a slot that follows it already, the pin moves where the master changed nothing that waits for an answer; else the
/// pick is refused and `review` comes first. `true` = the document changed.
pub fn take_version(doc: &mut Value, chapter: &str, scene: &str, representation: &str, placement: &Value) -> Result<bool, String> {
    let (pin, master) = version(placement)?;
    if follows(doc, scene, representation, &master.id) {
        return close_review(doc, chapter, scene, representation, placement, &Answers::default());
    }
    let mut next = doc.clone();
    let changed = set(&mut next, scene, representation, &pin, &master)?;
    reset_use(&mut next, &level(scene, representation))?;
    *doc = next;
    Ok(changed)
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
