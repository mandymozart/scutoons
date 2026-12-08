//! A newer version of a master against what its instance reads (MASTERS.md rules 3 and 7, the review a variant has for its
//! base, U8): what the master changed between the two versions, each change taken or left, and what the instance lays
//! over the newer version after that (`settle`). A change left stays as the instance reads it now: a changed value as its
//! overwrite, a spore or wire the master took out as its addition, one the master added left out of this use. The wires
//! of an added or taken-out spore go with it. The master's layout comes along unlisted; a place the use moved stays its
//! own. Plain canvas documents in and out: whoever follows a canvas may ask.
use std::collections::{BTreeSet, HashSet};

use protocol::spore_network as sp;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{overlaid, spore_of, value_at, CanvasDoc, Over};
use crate::builtin;
use deck_space::scene_based::Overwrite;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Added,
    Removed,
    Changed,
}

/// What becomes of a change here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    Waiting,
    Taken,
    Left,
}

/// One change of the master: where (an overwrite's path), in words (`label`), the master's value before and now, and
/// `yours` where the instance reads something else there (its overwrite).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub at: Vec<String>,
    pub what: What,
    pub label: String,
    pub was: Option<Value>,
    pub now: Option<Value>,
    pub yours: Option<Value>,
    pub fate: Fate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub at: Vec<String>,
    pub take: bool,
}

/// The answers of a review: single changes taken or left, and what becomes of the `rest` (none: they wait).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answers {
    #[serde(default)]
    pub changes: Vec<Answer>,
    #[serde(default)]
    pub rest: Option<bool>,
}

impl Answers {
    pub fn set(&mut self, at: &[String], take: bool) {
        self.changes.retain(|answer| answer.at != at);
        self.changes.push(Answer { at: at.to_vec(), take });
    }
}

/// a change's value in words: a text as it is, names in a row, a spore by its label, a wire by its ends
pub fn said(value: &Value) -> String {
    let word = |value: &Value| value.as_str().unwrap_or_default().to_string();
    match value {
        Value::String(text) => text.clone(),
        Value::Array(names) if names.is_empty() => "none".into(),
        Value::Array(names) => names.iter().map(word).collect::<Vec<_>>().join(", "),
        Value::Object(wire) if wire.contains_key("from") => format!("{} > {}", word(&value["from"]["spore"]), word(&value["to"]["spore"])),
        Value::Object(spore) => match spore.get("detail") {
            Some(detail) => format!("{}, {}", word(&value["label"]), word(detail)),
            None => word(&value["label"]),
        },
        other => other.to_string(),
    }
}

fn json<T: Serialize>(value: &T) -> Result<Value, String> {
    serde_json::to_value(value).map_err(|why| why.to_string())
}

fn at_spore(id: &str) -> Vec<String> {
    vec!["spores".into(), id.into()]
}

fn at_thread(id: &str) -> Vec<String> {
    vec!["threads".into(), id.into()]
}

fn at_text(id: &str) -> Vec<String> {
    ["spores", id, "interface", "items", builtin::PROMPT_ITEM, "text"].map(str::to_string).to_vec()
}

fn at_place(id: &str) -> Vec<String> {
    vec!["layout".into(), "placed".into(), id.into()]
}

fn spore<'a>(doc: &'a CanvasDoc, id: &str) -> Option<&'a sp::Spore> {
    doc.spores.iter().find(|spore| spore.id == id)
}

fn thread<'a>(doc: &'a CanvasDoc, id: &str) -> Option<&'a sp::Thread> {
    doc.threads.iter().find(|thread| thread.id == id)
}

/// `spore` holding `text` as its prompt; a spore without a prompt stays as it is
fn with_text(spore: &sp::Spore, text: Option<&str>) -> sp::Spore {
    let mut spore = spore.clone();
    if builtin::prompt_text(&spore).is_some() {
        let items = spore.interface.iter_mut().flat_map(|interface| &mut interface.items);
        for item in items.filter(|item| item.id == builtin::PROMPT_ITEM) {
            item.text = text.map(str::to_string);
        }
    }
    spore
}

/// the two spores differ in more than their prompt's text, which is a change of its own
fn differ(a: &sp::Spore, b: &sp::Spore) -> bool {
    builtin::prompt_text(a).is_some() != builtin::prompt_text(b).is_some() || with_text(a, None) != with_text(b, None)
}

fn touches(wire: Option<&sp::Thread>, spores: &HashSet<String>) -> bool {
    wire.is_some_and(|wire| spores.contains(&wire.from.spore) || spores.contains(&wire.to.spore))
}

fn thread_ids(old: &CanvasDoc, new: &CanvasDoc) -> Vec<String> {
    let added = new.threads.iter().filter(|wire| thread(old, &wire.id).is_none());
    old.threads.iter().chain(added).map(|wire| wire.id.clone()).collect()
}

/// the spores of the changes that come or go as a whole: their wires go with them
fn whole(changes: &[Change]) -> HashSet<String> {
    changes.iter().filter(|c| c.what != What::Changed && c.at[0] == "spores").map(|c| c.at[1].clone()).collect()
}

/// What the master changed from `old` to `new`, as the instance that lays `own` over `old` sees it, with the `answers`
/// so far. A spore or wire left out before is listed as left; where the instance reads the newer value already there is
/// nothing to ask.
pub fn changes(old: &CanvasDoc, new: &CanvasDoc, own: &Over, answers: &Answers) -> Result<Vec<Change>, String> {
    let read = overlaid(old, own)?;
    let mut found: Vec<Change> = Vec::new();
    let add = |found: &mut Vec<Change>, at: Vec<String>, label: String, was: Option<Value>, now: Option<Value>, yours: Option<Value>| {
        let what = match (&was, &now) {
            (None, _) => What::Added,
            (_, None) => What::Removed,
            _ => What::Changed,
        };
        let fate = if yours.is_some() && yours == now { Fate::Taken } else { Fate::Waiting };
        found.push(Change { at, what, label, was, now, yours, fate });
    };
    for was in &old.spores {
        let (id, now) = (was.id.as_str(), spore(new, &was.id));
        if own.without_spores.contains(id) {
            if let Some(now) = now {
                add(&mut found, at_spore(id), now.label.clone(), None, Some(json(now)?), None);
                if now == was {
                    found.last_mut().expect("just added").fate = Fate::Left;
                }
            }
            continue;
        }
        let Some(now) = now else {
            add(&mut found, at_spore(id), was.label.clone(), Some(json(was)?), None, None);
            continue;
        };
        let mine = spore(&read, id).unwrap_or(was);
        if differ(was, now) {
            let yours = differ(mine, was).then(|| json(mine)).transpose()?;
            add(&mut found, at_spore(id), now.label.clone(), Some(json(was)?), Some(json(now)?), yours);
            if !differ(mine, now) {
                found.last_mut().expect("just added").fate = Fate::Taken;
            }
        }
        if let (Some(before), Some(text)) = (builtin::prompt_text(was), builtin::prompt_text(now)) {
            if before != text {
                let yours = builtin::prompt_text(mine).filter(|mine| *mine != before).map(Value::from);
                add(&mut found, at_text(id), format!("{}, text", now.label), Some(before.into()), Some(text.into()), yours);
            }
        }
    }
    for now in new.spores.iter().filter(|now| spore(old, &now.id).is_none()) {
        add(&mut found, at_spore(&now.id), now.label.clone(), None, Some(json(now)?), None);
    }
    if old.variables != new.variables {
        let yours = (read.variables != old.variables).then(|| json(&read.variables)).transpose()?;
        add(&mut found, vec!["variables".into()], "Names".into(), Some(json(&old.variables)?), Some(json(&new.variables)?), yours);
    }
    let whole = whole(&found);
    let name = |id: &str| {
        let known = spore(new, id).or(spore(old, id)).or(spore(&read, id));
        known.map_or_else(|| id.to_string(), |spore| spore.label.clone())
    };
    for id in thread_ids(old, new) {
        let (was, now) = (thread(old, &id), thread(new, &id));
        if touches(was, &whole) || touches(now, &whole) {
            continue;
        }
        let out = own.without_threads.contains(&id);
        if was == now && !out {
            continue;
        }
        let Some(wire) = now.or(was) else { continue };
        let label = format!("{} > {}", name(&wire.from.spore), name(&wire.to.spore));
        if out {
            if let Some(now) = now {
                add(&mut found, at_thread(&id), label, None, Some(json(now)?), None);
                if was == Some(now) {
                    found.last_mut().expect("just added").fate = Fate::Left;
                }
            }
            continue;
        }
        let yours = thread(&read, &id).filter(|mine| was.is_some_and(|was| was != *mine)).map(json).transpose()?;
        add(&mut found, at_thread(&id), label, was.map(json).transpose()?, now.map(json).transpose()?, yours);
    }
    for answer in &answers.changes {
        let change = found.iter_mut().find(|change| change.at == answer.at);
        change.ok_or_else(|| format!("The master changed nothing at {}.", answer.at.join(" > ")))?.fate = if answer.take { Fate::Taken } else { Fate::Left };
    }
    if let Some(take) = answers.rest {
        for change in found.iter_mut().filter(|change| change.fate == Fate::Waiting) {
            change.fate = if take { Fate::Taken } else { Fate::Left };
        }
    }
    Ok(found)
}

/// What `own` adds under an id the newer master took, renamed: an addition is kept, beside the master's own.
fn renamed(old: &CanvasDoc, new: &CanvasDoc, own: &Over) -> Over {
    let mut next = own.clone();
    let mut taken = new.clone();
    taken.spores.extend(old.spores.iter().chain(&own.spores).cloned());
    taken.threads.extend(old.threads.iter().chain(&own.threads).cloned());
    for added in own.spores.iter().filter(|added| spore(old, &added.id).is_none() && spore(new, &added.id).is_some()) {
        let id = taken.free_spore_id(&added.id);
        let mut moved = added.clone();
        moved.id.clone_from(&id);
        if moved.address == format!("{}/{}", new.id, added.id) {
            moved.address = format!("{}/{id}", new.id);
        }
        for wire in &mut next.threads {
            for end in [&mut wire.from, &mut wire.to] {
                if end.spore == added.id {
                    end.spore.clone_from(&id);
                }
            }
        }
        for overwrite in next.overwrites.iter_mut().filter(|known| spore_of(&known.at) == Some(added.id.as_str())) {
            let place = if overwrite.at[0] == "layout" { 2 } else { 1 };
            overwrite.at[place].clone_from(&id);
        }
        if let Some(known) = next.spores.iter_mut().find(|known| known.id == added.id) {
            *known = moved.clone();
        }
        taken.spores.push(moved);
    }
    for wire in &mut next.threads {
        if thread(old, &wire.id).is_none() && thread(new, &wire.id).is_some() {
            wire.id = super::edit::free_thread_id(&taken);
            taken.threads.push(wire.clone());
        }
    }
    next
}

/// the inlets that take one wire and hold more, as (spore, inlet)
fn crowded(doc: &CanvasDoc) -> BTreeSet<(String, String)> {
    let one = |spore: &str, port: &str| {
        let items = doc.spores.iter().find(|s| s.id == spore).and_then(|s| s.interface.as_ref()).map(|i| &i.items);
        items.is_some_and(|items| items.iter().any(|item| item.id == port && item.dir == sp::Direction::In && item.accepts == sp::InterfaceAccepts::One))
    };
    let mut seen = HashSet::new();
    let mut crowded = BTreeSet::new();
    for wire in &doc.threads {
        let to = (wire.to.spore.clone(), wire.to.port.clone());
        if one(&to.0, &to.1) && !seen.insert(to.clone()) {
            crowded.insert(to);
        }
    }
    crowded
}

/// What the instance lays over `new` once the review's `changes` are answered: what is taken reads the master's, what
/// is left – or still waits – reads as it did over `old`. Refused when an inlet that takes one wire would get two.
pub fn settle(old: &CanvasDoc, new: &CanvasDoc, own: &Over, changes: &[Change]) -> Result<Over, String> {
    let read = overlaid(old, own)?;
    let mut next = renamed(old, new, own);
    next.without_spores.clear();
    next.without_threads.clear();
    let mut gone = HashSet::new();
    for change in changes.iter().filter(|c| c.at[0] == "spores" && c.what != What::Changed) {
        let id = &change.at[1];
        match (change.what, change.fate == Fate::Taken) {
            (What::Added, false) => {
                next.without_spores.insert(id.clone());
            }
            (What::Removed, true) => {
                gone.insert(id.clone());
            }
            (What::Removed, false) => {
                next.overwrites.retain(|known| spore_of(&known.at) != Some(id.as_str()));
                next.spores.extend(spore(&read, id).cloned());
                if let Some(value) = value_at(&json(&read)?, &at_place(id)).flatten() {
                    next.overwrites.push(Overwrite { at: at_place(id), value, seen: None });
                }
            }
            _ => {}
        }
    }
    let whole = whole(changes);
    for id in thread_ids(old, new) {
        let was = thread(old, &id).filter(|_| !own.without_threads.contains(&id));
        let now = thread(new, &id);
        if was == now {
            continue;
        }
        let mine = was.and_then(|_| thread(&read, &id));
        let want = if touches(thread(old, &id), &whole) || touches(now, &whole) {
            let left_out: HashSet<String> = next.without_spores.iter().cloned().collect();
            now.filter(|now| !touches(Some(*now), &left_out)).or(mine.filter(|mine| !touches(Some(*mine), &gone)))
        } else {
            let at = at_thread(&id);
            let taken = changes.iter().any(|change| change.at == at && change.fate == Fate::Taken);
            if taken { now } else { mine }
        };
        let at = at_thread(&id);
        next.overwrites.retain(|known| known.at != at);
        match (want, now) {
            (Some(want), Some(now)) if want == now => {}
            (Some(want), Some(now)) => next.overwrites.push(Overwrite { at, value: json(want)?, seen: Some(json(now)?) }),
            (Some(want), None) => next.threads.push(want.clone()),
            (None, Some(_)) => {
                next.without_threads.insert(id);
            }
            (None, None) => {}
        }
    }
    let newer = json(new)?;
    // a spore as a whole first: its prompt's text is settled over it
    let (spores, values): (Vec<&Change>, Vec<&Change>) =
        changes.iter().filter(|c| c.what == What::Changed && c.at[0] != "threads").partition(|c| c.at.len() == 2);
    for change in spores {
        let Some(now) = spore(new, &change.at[1]) else { continue };
        let want = if change.fate == Fate::Taken { now } else { spore(&read, &now.id).unwrap_or(now) };
        next.overwrites.retain(|known| known.at != change.at);
        if differ(want, now) {
            let value = json(&with_text(want, builtin::prompt_text(now).or(builtin::prompt_text(want))))?;
            next.overwrites.push(Overwrite { at: change.at.clone(), value, seen: change.now.clone() });
        }
    }
    for change in values {
        let want = if change.fate == Fate::Taken { &change.now } else if change.yours.is_some() { &change.yours } else { &change.was };
        next.overwrites.retain(|known| known.at != change.at);
        let reads = value_at(&json(&overlaid(new, &next)?)?, &change.at).flatten();
        if let Some(value) = want.clone().filter(|want| reads.as_ref() != Some(want)) {
            next.overwrites.push(Overwrite { at: change.at.clone(), value, seen: change.now.clone() });
        }
    }
    for place in next.overwrites.iter_mut().filter(|known| known.at[0] == "layout") {
        if spore_of(&place.at).is_some_and(|id| spore(new, id).is_some()) {
            place.seen = value_at(&newer, &place.at).flatten();
        }
    }
    let after = overlaid(new, &next)?;
    if let Some((id, port)) = crowded(&after).difference(&crowded(&read)).next() {
        let label = spore(&after, id).map_or(id.as_str(), |spore| spore.label.as_str());
        return Err(format!("{label} takes one wire at {port} and would get two: take or leave its wires together."));
    }
    Ok(next)
}
