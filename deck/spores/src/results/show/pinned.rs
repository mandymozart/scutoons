//! A show-cell instance's pin on its master's version (#1211, MASTERS.md rule 3): the exact version's document is kept
//! in the show's `canvases` under `generator:<id>@<version>`, so the cell reads it without the catalog and another cell
//! may stand on another version. The pin itself lives in the cell's typed `canvas` object (#1211 U1), not beside the
//! piece as a story slot's pin does.
use std::collections::BTreeSet;

use deck_space::masters::{self, Pinned, KIND};
use deck_space::placement_edit::{self, Entries};
use deck_space::rig::content::Pin;
use serde_json::Value;

use super::super::Results;
use super::{
    base, canvas, own_values, owner, point_at, read, reset_use, show_id, slot, slot_of, slots,
    store, use_over,
};
use crate::authoring::review::{self, Answers, Change, Fate};
use crate::authoring::{self, CanvasDoc, CANVASES, LIBRARY};
use crate::builtin;

/// The master's version the cell's instance took; `None` on a cell without a canvas, on the cell's own canvas and on an
/// instance of a canvas that has no catalog version (a shipped one, another cell's, a draft). One that names another
/// canvas is refused.
pub fn pin(doc: &Value, row: &str, column: &str) -> Result<Option<Pin>, String> {
    let Some(canvas) = canvas(doc, row, column) else {
        return Ok(None);
    };
    let cell = super::play_cell(doc, row, column)?;
    let Some(stored) = cell
        .get("canvas")
        .and_then(|use_| use_.get("pin"))
        .filter(|pin| !pin.is_null())
    else {
        return Ok(None);
    };
    let pin: Pin = serde_json::from_value(stored.clone())
        .map_err(|why| format!("The cell's pin is broken: {why}"))?;
    if masters::master_id(canvas) != Some(pin.id.as_str()) || !pin.exact() {
        return Err(format!(
            "The cell's pin {} is no version of {canvas}.",
            pin.selector(KIND)
        ));
    }
    Ok(Some(pin))
}

/// The document the show holds for the cell's canvas: its master at the pinned version, else the canvas under its
/// address. `None` = a shipped canvas, or none. A pinned version the show does not hold is refused, never read from
/// another one.
pub(super) fn held(doc: &Value, row: &str, column: &str) -> Result<Option<CanvasDoc>, String> {
    let Some(canvas) = canvas(doc, row, column) else {
        return Ok(None);
    };
    let Some(pin) = pin(doc, row, column)? else {
        return authoring::read(doc, canvas);
    };
    let key = pin.selector(KIND);
    authoring::read_at(doc, &key, canvas)?
        .map(Some)
        .ok_or_else(|| {
            format!("{key} is missing: the show does not hold the version this cell is pinned to.")
        })
}

/// The canvas the cell stands on, nothing of the use laid over it: the pinned document of an instance, the show's own
/// canvas, or a shipped one. `None` when the cell's address names no canvas.
pub fn master(doc: &Value, row: &str, column: &str) -> Result<Option<CanvasDoc>, String> {
    if let Some(held) = held(doc, row, column)? {
        return Ok(Some(held));
    }
    match canvas(doc, row, column) {
        Some(canvas) if builtin::ships(canvas) => {
            authoring::resolve(doc, canvas, base(doc, row, column).as_ref(), column).map(Some)
        }
        _ => Ok(None),
    }
}

/// `master`, refused when `canvas` (the cell's address) names none.
pub(super) fn master_of(
    doc: &Value,
    row: &str,
    column: &str,
    canvas: &str,
) -> Result<CanvasDoc, String> {
    master(doc, row, column)?.ok_or_else(|| format!("{canvas} is no canvas."))
}

/// The key the cell's canvas is kept under in the show: the pinned version's selector, else its address.
pub fn stands_on(doc: &Value, row: &str, column: &str) -> Result<Option<String>, String> {
    let address = canvas(doc, row, column);
    Ok(pin(doc, row, column)?
        .map(|pin| pin.selector(KIND))
        .or(address.map(str::to_string)))
}

/// The Library master the cell is an instance of, pinned or on its draft: its address.
fn followed(doc: &Value, row: &str, column: &str) -> Option<String> {
    let address = canvas(doc, row, column)?;
    follows(doc, row, column, address).then(|| address.to_string())
}

/// What to ask scene-content for before `standing` or `update`: the newest version of each master a cell follows.
pub fn selectors(doc: &Value) -> Vec<String> {
    slots(doc)
        .into_iter()
        .filter_map(|(row, column)| followed(doc, &row, &column))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// How the cell's instance stands to its master in `entries` (asked with `selectors`): on the newest version, on an
/// older one with the newest named, or its master is gone. `None` = the cell has no pin.
pub fn standing(
    doc: &Value,
    row: &str,
    column: &str,
    entries: &Entries,
) -> Result<Option<Pinned>, String> {
    Ok(pin(doc, row, column)?.map(|pin| {
        let newest = entries
            .get(&format!("{KIND}:{}", pin.id))
            .and_then(placement_edit::pin_of);
        masters::pinned(&pin, newest.as_ref())
    }))
}

/// The version of its master the cell may take: its scene-content entry, for `review` and `close_review`. `first`: the
/// cell stands on the master's draft and gets its first pin.
#[derive(Debug, Clone, PartialEq)]
pub struct Update {
    pub placement: Value,
    pub first: bool,
}

/// The newer version the cell may take; on a master's draft the published one, unless that is older than the draft.
pub fn update(
    doc: &Value,
    row: &str,
    column: &str,
    entries: &Entries,
) -> Result<Option<Update>, String> {
    let Some(address) = followed(doc, row, column) else {
        return Ok(None);
    };
    let Some(placement) = entries.get(&address) else {
        return Ok(None);
    };
    let first = match standing(doc, row, column, entries)? {
        Some(Pinned::Older { .. }) => false,
        Some(_) => return Ok(None),
        None => {
            let (_, published) = version(placement)?;
            if held(doc, row, column)?.is_some_and(|draft| draft.version > published.version) {
                return Ok(None);
            }
            true
        }
    };
    Ok(Some(Update {
        placement: placement.clone(),
        first,
    }))
}

/// A published master out of its scene-content entry: the pin an instance takes and the document at that version.
pub fn version(placement: &Value) -> Result<(Pin, CanvasDoc), String> {
    crate::results::story::pinned::version(placement)
}

/// whether the cell is an instance of the Library master `address` already, pinned or not
fn follows(doc: &Value, row: &str, column: &str, address: &str) -> bool {
    canvas(doc, row, column) == Some(address)
        && !builtin::ships(address)
        && (matches!(pin(doc, row, column), Ok(Some(_)))
            || matches!(held(doc, row, column), Ok(Some(held)) if held.home == LIBRARY))
}

/// The version kept in the show and the cell pointed at it; the copies no cell is pinned to go.
fn set(
    doc: &mut Value,
    row: &str,
    column: &str,
    pin: &Pin,
    master: &CanvasDoc,
) -> Result<bool, String> {
    let key = pin.selector(KIND);
    let mut next = doc.clone();
    authoring::store_at(&mut next, &key, master)?;
    // the stored document passes the same checks every read makes
    authoring::read_at(&next, &key, &master.id)?;
    point_at(&mut next, row, column, &master.id, Some(pin))?;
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
        self.changes
            .iter()
            .any(|change| change.fate == Fate::Waiting)
    }
}

/// The review and what the use lays over the version once it closes as answered.
fn reviewed(
    doc: &Value,
    row: &str,
    column: &str,
    master: &CanvasDoc,
    answers: &Answers,
) -> Result<(Review, authoring::Over), String> {
    let slot = slot_of(doc, row, column)?;
    let own = use_over(doc, &slot.level, &master.id)?;
    let mut review = Review {
        name: master.name.clone(),
        version: master.version,
        changes: Vec::new(),
        dropped: Vec::new(),
        problem: None,
    };
    // a pinned version the show lost has nothing to compare: the cell takes the one at hand
    let Ok(Some(stands_on)) = held(doc, row, column) else {
        return Ok((review, own));
    };
    review.changes = review::changes(&stands_on, master, &own, answers)?;
    let next = match review::settle(&stands_on, master, &own, &review.changes) {
        Ok(next) => next,
        Err(why) => {
            review.problem = Some(why);
            return Ok((review, own));
        }
    };
    let declared = authoring::overlaid(master, &next)?.variables;
    review.dropped = own_values(doc, row, column)?
        .0
        .keys()
        .filter(|name| !declared.contains(*name))
        .cloned()
        .collect();
    Ok((review, next))
}

/// The review in front of the version `placement` is (MASTERS.md rule 3); `None` on a cell that is no instance of this
/// master, or is pinned to this version with nothing left out.
pub fn review(
    doc: &Value,
    row: &str,
    column: &str,
    placement: &Value,
    answers: &Answers,
) -> Result<Option<Review>, String> {
    let (to, master) = version(placement)?;
    if !follows(doc, row, column, &master.id) {
        return Ok(None);
    }
    let (review, _) = reviewed(doc, row, column, &master, answers)?;
    let there = pin(doc, row, column)?.is_some_and(|pin| pin.version == to.version);
    Ok((!there || !review.changes.is_empty()).then_some(review))
}

/// The review closed: each change taken or left as answered, what is left laid over the new version by the use, and the
/// pin moved. Own values, additions, versions and pick stay. Refused while a change waits and on a cell that is no
/// instance of this master. `true` = the document changed.
pub fn close_review(
    doc: &mut Value,
    row: &str,
    column: &str,
    placement: &Value,
    answers: &Answers,
) -> Result<bool, String> {
    let (pin, master) = version(placement)?;
    if !follows(doc, row, column, &master.id) {
        return Err(format!("The cell is no instance of {}.", master.id));
    }
    let (review, own) = reviewed(doc, row, column, &master, answers)?;
    if let Some(why) = review.problem {
        return Err(why);
    }
    if review.waits() {
        let waiting: Vec<&str> = review
            .changes
            .iter()
            .filter(|c| c.fate == Fate::Waiting)
            .map(|c| c.label.as_str())
            .collect();
        return Err(format!(
            "{} v{} changed what this instance follows: take or leave {}.",
            master.name,
            master.version,
            waiting.join("; ")
        ));
    }
    let slot = slot_of(doc, row, column)?;
    let mut next = doc.clone();
    set(&mut next, row, column, &pin, &master)?;
    if use_over(doc, &slot.level, &master.id)? != own {
        let results_owner = owner(show_id(doc)?, &slot.level);
        let mut results = read(doc, &slot.level)?.unwrap_or_else(|| Results::new(results_owner));
        results.set_over(&master.id, own);
        store(&mut next, &slot.level, &results)?;
    }
    let changed = next != *doc;
    *doc = next;
    Ok(changed)
}

/// A published master picked as the cell's instance: the cell names it and is pinned to the version taken. Picked again
/// on a cell that follows it already, the pin moves where the master changed nothing that waits for an answer; else the
/// pick is refused and `review` comes first. A direct piece or file the cell held is preserved as the canvas source.
/// `true` = the document changed.
pub fn take_version(
    doc: &mut Value,
    row: &str,
    column: &str,
    placement: &Value,
) -> Result<bool, String> {
    let (pin, master) = version(placement)?;
    if follows(doc, row, column, &master.id) {
        return close_review(doc, row, column, placement, &Answers::default());
    }
    let mut next = doc.clone();
    let changed = set(&mut next, row, column, &pin, &master)?;
    if let Some(slot) = slot(&next, row, column)? {
        reset_use(&mut next, &slot.level)?;
    }
    *doc = next;
    Ok(changed)
}

/// Drop the master versions no cell is pinned to: the catalog keeps them.
pub(super) fn prune(doc: &mut Value) {
    let used: BTreeSet<String> = slots(doc)
        .into_iter()
        .filter_map(|(row, column)| pin(doc, &row, &column).ok().flatten())
        .map(|pin| pin.selector(KIND))
        .collect();
    if let Some(map) = doc.get_mut(CANVASES).and_then(Value::as_object_mut) {
        map.retain(|key, _| !key.contains('@') || used.contains(key));
    }
}
