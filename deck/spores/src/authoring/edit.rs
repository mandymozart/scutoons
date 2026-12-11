//! The canvas document's edit commands (#1153, TRANSFORMS §6a): what changes a stored canvas's weave –
//! spores moved, added and removed, wires drawn, cut and moved – applied at the canvas's home, where every
//! change bumps `version` and reaches every instance sharing the weave. On an instance a command is what its
//! `Change` says (MASTERS.md rule 7), held by the use over its master (`CanvasDoc::over`), the master untouched: a
//! parameter or a place is an overwrite, a spore added and the wires to and from it are additions; a change of the
//! master's own spores or wires makes the canvas a copy (`CanvasDoc::makes_copy`, done by `story::canvas_edit`). `check` is
//! the canvas's authored weave for the use the edit comes from (`authoring::author` with the slot's source injected)
//! – the socket rules of `spore_checks` decide what may be wired; a stored wire whose end is no spore stays as the
//! broken wire it is (§types), never silently dropped.
use serde::{Deserialize, Serialize};

use super::{overlaid, slug, value_at, CanvasDoc, Over};
use crate::builtin;
use protocol::spore_checks::{self, SporeJoin};
use protocol::spore_network as sp;
use protocol::spore_text::Language;
use deck_space::scene_based::Overwrite;
use std::collections::HashSet;

/// what a weave change asked of a canvas away from its home hears (`story::canvas_edit` never asks it: an instance's
/// change is laid over its master or lands on a copy)
pub const NOT_AT_HOME: &str = "The canvas's weave changes at its home.";

/// One change of a stored canvas's weave, as `results::edit::Command` is one change of a use's results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// spores carried to these places (canvas rems): the carry's end, a group moves by its members
    Move { at: Vec<(String, sp::Point)> },
    /// a spore made of a candidate (`registry::candidates`), placed at `at`; `join` wires the outlet the
    /// add grew from into the chosen inlet at once
    Add {
        // boxed: a spore is ~384 bytes, the other commands a few words (clippy::large_enum_variant)
        spore: Box<sp::Spore>,
        at: sp::Point,
        join: Option<SporeJoin>,
    },
    /// spores taken off the canvas; wires that end at them stay as broken wires (§types), groups and
    /// placed places let them go
    Remove { ids: Vec<String> },
    /// a wire drawn from an outlet to an inlet
    Connect { from: sp::End, to: sp::End },
    /// a wire cut, by its thread id
    Cut { thread: String },
    /// a wire's inlet end moved onto another inlet
    Reconnect { thread: String, to: sp::End },
    /// a text a spore holds set: a prompt spore's prompt (#1177), variables in braces, or Frame's or Render's
    /// look (#1224) – on an instance either is an overwrite of the master's text, never a copy
    SetText { spore: String, text: String },
    /// one named text item of a spore set (#1225 unit 11): Render's `preset`, or any other item the spore holds;
    /// on an instance an overwrite of the master's text, never a copy
    SetItemText { spore: String, item: String, text: String },
    /// one of the master's own prompt variables declared or taken back (#1177): the names each use sets a value for
    Declare { name: String, declared: bool },
    /// a control item's value set inside its range (Frame's and Render's Line and Hold)
    SetValue { spore: String, item: String, value: f64 },
}

/// What a command is to an instance (MASTERS.md rule 7, classical inheritance): a changed parameter or place is an
/// overwrite and the instance stays one; an added spore lies over the master; taking out or rewiring the master's own
/// spores or wires is a new class – a copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Overwrite,
    Addition,
    Weave,
}

impl Command {
    pub fn change(&self) -> Change {
        match self {
            Command::Move { .. }
            | Command::SetText { .. }
            | Command::SetItemText { .. }
            | Command::Declare { .. }
            | Command::SetValue { .. } => Change::Overwrite,
            Command::Add { .. } => Change::Addition,
            Command::Remove { .. } | Command::Connect { .. } | Command::Cut { .. } | Command::Reconnect { .. } => {
                Change::Weave
            }
        }
    }

    /// Where in the canvas document an overwrite of this command lands: the paths of `scene_based::Overwrite`,
    /// field names from the top and a spore by its id. Empty for any other change.
    pub fn overwrite_paths(&self, _doc: &CanvasDoc) -> Vec<Vec<String>> {
        let path = |parts: &[&str]| parts.iter().map(|part| part.to_string()).collect::<Vec<_>>();
        match self {
            Command::Move { at } => at.iter().map(|(id, _)| path(&["layout", "placed", id])).collect(),
            Command::SetText { spore, .. } => {
                // one command names no item: a prompt spore's text is its prompt, a condition's its expression, Frame's and Render's its look.
                // Every path is returned; a spore holds only one of them and a missing one lands nowhere.
                vec![
                    path(&["spores", spore, "interface", "items", builtin::PROMPT_ITEM, "text"]),
                    path(&["spores", spore, "interface", "items", builtin::CONDITION_ITEM, "text"]),
                    path(&["spores", spore, "interface", "items", builtin::FRAME_LOOK, "text"]),
                ]
            }
            Command::SetItemText { spore, item, .. } => vec![path(&["spores", spore, "interface", "items", item, "text"])],
            Command::Declare { .. } => vec![path(&["variables"])],
            Command::SetValue { spore, item, .. } => vec![path(&["spores", spore, "interface", "items", item, "value"])],
            _ => Vec::new(),
        }
    }
}

/// a place the canvas keeps: finite and inside the canvas's reach, as `results::canvas::valid` says
fn valid(point: &sp::Point) -> bool {
    point.x.abs() <= f64::from(i32::MAX) && point.y.abs() <= f64::from(i32::MAX)
}

/// a thread id the canvas does not use yet: `wire`, `wire-2`, `wire-3` …
pub(super) fn free_thread_id(doc: &CanvasDoc) -> String {
    let mut n = 0;
    loop {
        let id = if n == 0 {
            "wire".to_string()
        } else {
            format!("wire-{}", n + 1)
        };
        if !doc.threads.iter().any(|thread| thread.id == id) {
            return id;
        }
        n += 1;
    }
}

impl CanvasDoc {
    /// A spore id the canvas does not use yet: the name's slug, numbered `-2`, `-3` … when taken.
    /// `source` stays free for the use's own injected source.
    pub fn free_spore_id(&self, name: &str) -> String {
        let taken = |id: &str| {
            id == builtin::SOURCE || self.spores.iter().any(|spore| spore.id == id)
        };
        let base = slug(name);
        let base = if base.is_empty() { "spore" } else { base.as_str() };
        let mut n = 1;
        loop {
            let id = if n == 1 {
                base.to_string()
            } else {
                format!("{base}-{n}")
            };
            if !taken(&id) {
                return id;
            }
            n += 1;
        }
    }

    /// Whether the command touches only what the use `own` adds: its added spores taken out, a wire to or from one
    /// drawn, its own wires cut or moved (a wire moved so that it joins two of the master's spores is a wire of the
    /// master's weave). Such a weave command is the use's, never a change of the master's weave.
    fn on_additions(&self, command: &Command, own: &Over) -> bool {
        let added = |id: &str| own.adds_spore(id) && !self.spores.iter().any(|spore| spore.id == id);
        let own_wire = |id: &str| {
            own.threads.iter().find(|wire| wire.id == id && !self.threads.iter().any(|known| known.id == id))
        };
        match command {
            Command::Remove { ids } => !ids.is_empty() && ids.iter().all(|id| added(id)),
            Command::Connect { from, to } => added(&from.spore) || added(&to.spore),
            Command::Cut { thread } => own_wire(thread).is_some(),
            Command::Reconnect { thread, to } => {
                own_wire(thread).is_some_and(|wire| own.adds_spore(&wire.from.spore) || own.adds_spore(&to.spore))
            }
            _ => false,
        }
    }

    /// Whether an instance's command makes its canvas a copy (MASTERS.md rule 7): it takes out or rewires the master's
    /// own spores or wires, a new class. Every other command is laid over the master (`over`).
    pub fn makes_copy(&self, command: &Command, own: &Over) -> bool {
        command.change() == Change::Weave && !self.on_additions(command, own)
    }

    /// An instance's command (MASTERS.md rule 7): what the use lays over its master after it, the master untouched.
    /// The command runs on the master as this use reads it (`overlaid`) with the same checks as at home. A parameter
    /// or a place is an overwrite where it differs from the master – where it is the master's again, taken back. An
    /// added spore, and a wire to or from one, is the use's addition: the spores and wires the master does not hold,
    /// an added spore's place an overwrite; taking out an added spore takes its wires and its place with it. `None` =
    /// the command changed nothing. A command that makes a copy (`makes_copy`) is not laid over: refused.
    pub fn over(&self, slot: &str, check: &sp::Weave, command: &Command, own: &Over) -> Result<Option<Over>, String> {
        let change = command.change();
        if self.makes_copy(command, own) {
            return Err(NOT_AT_HOME.into());
        }
        if matches!(command, Command::Add { spore, .. } if own.without_spores.contains(&spore.id)) {
            return Err("The master has a spore of this id, left out here.".into());
        }
        let mut read = overlaid(self, own)?;
        read.home = slot.into();
        let wires: HashSet<String> = read.threads.iter().map(|thread| thread.id.clone()).collect();
        let before: HashSet<String> = read.spores.iter().map(|spore| spore.id.clone()).collect();
        if !read.edit(slot, check, command)? {
            return Ok(None);
        }
        // a new wire never takes the id of one the use left out
        for i in 0..read.threads.len() {
            let id = &read.threads[i].id;
            if !wires.contains(id) && own.without_threads.contains(id) {
                let mut taken = read.clone();
                taken.threads.extend(self.threads.iter().cloned());
                read.threads[i].id = free_thread_id(&taken);
            }
        }
        let json = |doc: &CanvasDoc| serde_json::to_value(doc).map_err(|why| why.to_string());
        let (master, after) = (json(self)?, json(&read)?);
        let mut next = own.clone();
        let overwrite = |next: &mut Over, at: Vec<String>| -> Result<(), String> {
            let Some(value) = value_at(&after, &at).flatten() else {
                return Ok(());
            };
            let seen = value_at(&master, &at).flatten();
            next.overwrites.retain(|known| known.at != at);
            // taken back where the use reads this value without it (its spore may be overwritten as a whole)
            if value_at(&json(&overlaid(self, next)?)?, &at).flatten().as_ref() != Some(&value) {
                next.overwrites.push(Overwrite { at, value, seen });
            }
            Ok(())
        };
        if change == Change::Overwrite {
            for at in command.overwrite_paths(self) {
                overwrite(&mut next, at)?;
            }
        } else {
            let master_spores: HashSet<&str> = self.spores.iter().map(|spore| spore.id.as_str()).collect();
            let master_threads: HashSet<&str> = self.threads.iter().map(|thread| thread.id.as_str()).collect();
            // an addition kept under an id the master took since stays with the use as it was
            let clashing = |id: &str| master_spores.contains(id);
            next.spores = own.spores.iter().filter(|spore| clashing(&spore.id)).cloned()
                .chain(read.spores.iter().filter(|spore| !master_spores.contains(spore.id.as_str())).cloned())
                .collect();
            let gone: HashSet<&str> = match command {
                Command::Remove { ids } => ids.iter().map(String::as_str).collect(),
                _ => HashSet::new(),
            };
            next.threads = own.threads.iter().filter(|thread| master_threads.contains(thread.id.as_str())).cloned()
                .chain(read.threads.iter().filter(|thread| {
                    !master_threads.contains(thread.id.as_str())
                        && !gone.contains(thread.from.spore.as_str())
                        && !gone.contains(thread.to.spore.as_str())
                }).cloned())
                .collect();
            next.overwrites.retain(|known| super::spore_of(&known.at).is_none_or(|id| !gone.contains(id)));
            let new: Vec<String> = read.spores.iter().filter(|spore| !before.contains(&spore.id)).map(|spore| spore.id.clone()).collect();
            for id in new {
                overwrite(&mut next, vec!["layout".into(), "placed".into(), id])?;
            }
        }
        Ok((next != *own).then_some(next))
    }

    /// One canvas command at this use's home (`slot` is the use's owner, `story:<chapter>/<level>`):
    /// the weave change applied and `version` bumped. An instance changes nothing here: what it lays over its master
    /// goes through `over`; `false` = the command changed nothing,
    /// as `results::edit::Command` says.
    pub fn edit(&mut self, slot: &str, check: &sp::Weave, command: &Command) -> Result<bool, String> {
        if self.use_at(slot).locked() {
            return Err(NOT_AT_HOME.into());
        }
        let refusal = |why: spore_checks::WireRefusal| why.sentence(Language::English);
        let changed = match command {
            Command::Move { at } => {
                let mut placed = Vec::new();
                for (id, point) in at {
                    if !valid(point) {
                        return Err("That place is off the canvas.".into());
                    }
                    if self.spores.iter().any(|spore| spore.id == *id) || id == builtin::SOURCE {
                        placed.push((id.clone(), point.clone()));
                    }
                }
                if placed.is_empty() {
                    false
                } else {
                    self.layout
                        .get_or_insert_with(Default::default)
                        .placed
                        .get_or_insert_with(Default::default)
                        .extend(placed);
                    true
                }
            }
            Command::Add { spore, at, join } => {
                if spore.id.is_empty() || spore.id == builtin::SOURCE {
                    return Err("The spore needs an id of its own.".into());
                }
                if self.spores.iter().any(|known| known.id == spore.id) {
                    return Err("The canvas has a spore of this id.".into());
                }
                if !valid(at) {
                    return Err("That place is off the canvas.".into());
                }
                if let Some(problem) = spore_checks::interface_problems(spore).into_iter().next() {
                    return Err(problem.text);
                }
                let wire = join
                    .as_ref()
                    .map(|join| -> Result<sp::Thread, String> {
                        let output =
                            spore_checks::endpoint(check, &join.from, sp::Direction::Out)
                                .and_then(|output| {
                                    spore_checks::check_pair(
                                        output,
                                        spore_checks::socket(spore, &join.inlet, sp::Direction::In)?,
                                    )
                                    .map(|_| output)
                                })
                                .map_err(refusal)?;
                        Ok(sp::Thread {
                            id: free_thread_id(self),
                            from: join.from.clone(),
                            to: sp::End {
                                spore: spore.id.clone(),
                                port: join.inlet.clone(),
                            },
                            signal: output.signal,
                            label: None,
                            home: None,
                            crosses: None,
                            count: None,
                        })
                    })
                    .transpose()?;
                self.layout
                    .get_or_insert_with(Default::default)
                    .placed
                    .get_or_insert_with(Default::default)
                    .insert(spore.id.clone(), at.clone());
                self.spores.push(sp::Spore::clone(spore));
                self.threads.extend(wire);
                true
            }
            Command::Remove { ids } => {
                if ids.iter().any(|id| id == builtin::OUTPUT) {
                    return Err("The slot's output stays on the canvas.".into());
                }
                let gone: std::collections::HashSet<&str> = ids.iter().map(String::as_str).collect();
                if self.spores.iter().all(|spore| !gone.contains(spore.id.as_str())) {
                    return Ok(false);
                }
                self.spores
                    .retain(|spore| !gone.contains(spore.id.as_str()));
                if let Some(layout) = self.layout.as_mut() {
                    if let Some(placed) = layout.placed.as_mut() {
                        placed.retain(|id, _| !gone.contains(id.as_str()));
                    }
                    if let Some(groups) = layout.groups.as_mut() {
                        for group in groups.iter_mut() {
                            group.spores.retain(|id| !gone.contains(id.as_str()));
                        }
                        groups.retain(|group| !group.spores.is_empty());
                    }
                }
                // the wires stay: a wire whose end is no spore is the broken wire it is (§types)
                true
            }
            Command::Connect { from, to } => {
                spore_checks::check_wire(check, from, to, |_| false).map_err(refusal)?;
                if self
                    .threads
                    .iter()
                    .any(|thread| &thread.from == from && &thread.to == to)
                {
                    return Ok(false);
                }
                let signal = spore_checks::endpoint(check, from, sp::Direction::Out)
                    .map_err(refusal)?
                    .signal;
                self.threads.push(sp::Thread {
                    id: free_thread_id(self),
                    from: from.clone(),
                    to: to.clone(),
                    signal,
                    label: None,
                    home: None,
                    crosses: None,
                    count: None,
                });
                true
            }
            Command::Cut { thread } => {
                let before = self.threads.len();
                self.threads.retain(|known| known.id != *thread);
                self.threads.len() != before
            }
            Command::Reconnect { thread, to } => {
                let Some(index) = self.threads.iter().position(|known| known.id == *thread) else {
                    return Ok(false);
                };
                if &self.threads[index].to == to {
                    return Ok(false);
                }
                let from = self.threads[index].from.clone();
                let lifted = self.threads[index].id.clone();
                spore_checks::check_wire(check, &from, to, |id| id == lifted.as_str())
                    .map_err(refusal)?;
                self.threads[index].to = to.clone();
                true
            }
            Command::SetText { spore, text } => {
                let Some(known) = self.spores.iter_mut().find(|known| known.id == *spore) else {
                    return Err("This spore holds no text.".into());
                };
                let (item_id, prompt, look) = match known.kind.as_str() {
                    builtin::PROMPT => (builtin::PROMPT_ITEM, true, false),
                    builtin::CONDITION => (builtin::CONDITION_ITEM, false, false),
                    builtin::FRAME => (builtin::FRAME_LOOK, false, true),
                    builtin::RENDER_SPORE => (builtin::FRAME_LOOK, false, true),
                    _ => return Err("This spore holds no text.".into()),
                };
                let label = known.label.clone();
                let item = known
                    .interface
                    .as_mut()
                    .and_then(|interface| interface.items.iter_mut().find(|item| item.id == item_id))
                    .ok_or("This spore holds no text.")?;
                if item.text.as_deref() == Some(text.as_str()) {
                    return Ok(false);
                }
                if prompt {
                    // what the engine cannot read is refused here, not at the run: a broken brace, a function, a list;
                    // a condition's wrong expression is kept and says what is wrong on its card, where it was typed
                    if let Some(problem) = deck_space::variables::syntax_problems(text).into_iter().next() {
                        return Err(problem.text);
                    }
                }
                if look && deck_space::story::Look::parse(text).is_none() {
                    return Err(format!("{}: its look {text:?} is no look.", label));
                }
                item.text = Some(text.clone());
                true
            }
            Command::SetItemText { spore, item, text } => {
                let Some(known) = self.spores.iter_mut().find(|known| known.id == *spore) else {
                    return Err("This spore holds no text.".into());
                };
                let label = known.label.clone();
                let held = known
                    .interface
                    .as_mut()
                    .and_then(|interface| interface.items.iter_mut().find(|held| held.id == *item))
                    .ok_or("This spore holds no text.")?;
                if held.text.as_deref() == Some(text.as_str()) {
                    return Ok(false);
                }
                // the same guards SetText applies, chosen by the item's id
                if *item == builtin::PROMPT_ITEM {
                    let problem = deck_space::variables::syntax_problems(text).into_iter().next();
                    if let Some(problem) = problem {
                        return Err(problem.text);
                    }
                }
                if *item == builtin::FRAME_LOOK && deck_space::story::Look::parse(text).is_none() {
                    return Err(format!("{label}: its look {text:?} is no look."));
                }
                held.text = Some(text.clone());
                true
            }
            Command::SetValue { spore, item, value } => {
                let item = self
                    .spores
                    .iter_mut()
                    .find(|known| known.id == *spore)
                    .and_then(|known| known.interface.as_mut())
                    .and_then(|interface| interface.items.iter_mut().find(|known| known.id == *item))
                    .filter(|item| item.signal == sp::Signal::Control && item.dir == sp::Direction::In)
                    .ok_or("This spore holds no such value.")?;
                let (min, max) = (item.min.unwrap_or(f64::MIN), item.max.unwrap_or(f64::MAX));
                if !(value.is_finite() && (min..=max).contains(value)) {
                    return Err(format!("{} takes {min} to {max}.", item.label));
                }
                if item.value == Some(*value) {
                    return Ok(false);
                }
                item.value = Some(*value);
                true
            }
            Command::Declare { name, declared } => {
                if *declared {
                    deck_space::variables::declarable(name)?;
                    self.variables.insert(name.clone())
                } else {
                    self.variables.remove(name)
                }
            }
        };
        if changed {
            self.version = self.version.saturating_add(1);
        }
        Ok(changed)
    }
}

/// The layout as a spore carry previews it: the carried spores' places laid over `doc` for this frame.
pub fn preview(doc: &sp::Canvas, at: &[(String, sp::Point)]) -> sp::Canvas {
    let mut next = doc.clone();
    let placed = next.placed.get_or_insert_with(Default::default);
    for (id, point) in at {
        placed.insert(id.clone(), point.clone());
    }
    next
}
