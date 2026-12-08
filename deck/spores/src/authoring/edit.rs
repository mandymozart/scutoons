//! The canvas document's edit commands (#1153, TRANSFORMS §6a): what changes a stored canvas's weave –
//! spores moved, added and removed, wires drawn, cut and moved – applied at the canvas's home, where every
//! change bumps `version` and reaches every instance sharing the weave. On an instance a command is what its
//! `Change` says (MASTERS.md rule 7): a parameter or a place is an overwrite the use holds over its master
//! (`CanvasDoc::overwrite`), the master untouched; an added spore and a change of the master's own weave are
//! still refused with "Clone it first" (the host offers `clone_for_slot`). `check` is the canvas's authored weave for the
//! use the edit comes from (`authoring::author` with the slot's source injected) – the socket rules of
//! `spore_checks` decide what may be wired; a stored wire whose end is no spore stays as the broken wire it
//! is (§types), never silently dropped.
use serde::{Deserialize, Serialize};

use super::{overlaid, slug, value_at, CanvasDoc};
use crate::builtin;
use protocol::spore_checks::{self, SporeJoin};
use protocol::spore_network as sp;
use protocol::spore_text::Language;
use deck_space::scene_based::Overwrite;

/// an instance's answer to an added spore or a change of the master's own weave (§6a.1: prompted "Clone it first")
pub const CLONE_FIRST: &str = "Clone it first.";

/// One change of a stored canvas's weave, as `results::edit::Command` is one change of a use's results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    /// spores carried to these places (canvas rems): the carry's end, a group moves by its members
    Move { at: Vec<(String, sp::Point)> },
    /// a spore made of a candidate (`builtin::candidates`), placed at `at`; `join` wires the outlet the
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
    /// a prompt spore's text set (#1177): the prompt the master's weave holds, variables in braces
    SetText { spore: String, text: String },
    /// one of the master's own prompt variables declared or taken back (#1177): the names each use sets a value for
    Declare { name: String, declared: bool },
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
            Command::Move { .. } | Command::SetText { .. } | Command::Declare { .. } => Change::Overwrite,
            Command::Add { .. } => Change::Addition,
            Command::Remove { .. } | Command::Connect { .. } | Command::Cut { .. } | Command::Reconnect { .. } => {
                Change::Weave
            }
        }
    }

    /// Where in the canvas document an overwrite of this command lands: the paths of `scene_based::Overwrite`,
    /// field names from the top and a spore by its id. Empty for any other change.
    pub fn overwrite_paths(&self) -> Vec<Vec<String>> {
        let path = |parts: &[&str]| parts.iter().map(|part| part.to_string()).collect::<Vec<_>>();
        match self {
            Command::Move { at } => at.iter().map(|(id, _)| path(&["layout", "placed", id])).collect(),
            Command::SetText { spore, .. } => {
                vec![path(&["spores", spore, "interface", "items", builtin::PROMPT_ITEM, "text"])]
            }
            Command::Declare { .. } => vec![path(&["variables"])],
            _ => Vec::new(),
        }
    }
}

/// a place the canvas keeps: finite and inside the canvas's reach, as `results::canvas::valid` says
fn valid(point: &sp::Point) -> bool {
    point.x.abs() <= f64::from(i32::MAX) && point.y.abs() <= f64::from(i32::MAX)
}

/// a thread id the canvas does not use yet: `wire`, `wire-2`, `wire-3` …
fn free_thread_id(doc: &CanvasDoc) -> String {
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

    /// An instance's command that is an overwrite (`Change::Overwrite`): the use's overwrites `own` after it, the
    /// master untouched. The command runs on the master as this use reads it – its overwrites laid over – with the
    /// same checks as at home; each place it touched then holds an overwrite where it differs from the master, and
    /// where it is the master's again its overwrite is taken back. `None` = the command changed nothing. Refused
    /// with "Clone it first" for an added spore or a change of the master's own weave.
    pub fn overwrite(
        &self,
        slot: &str,
        check: &sp::Weave,
        command: &Command,
        own: &[Overwrite],
    ) -> Result<Option<Vec<Overwrite>>, String> {
        if command.change() != Change::Overwrite {
            return Err(CLONE_FIRST.into());
        }
        let mut read = overlaid(self, own)?;
        read.home = slot.into();
        if !read.edit(slot, check, command)? {
            return Ok(None);
        }
        let json = |doc: &CanvasDoc| serde_json::to_value(doc).map_err(|why| why.to_string());
        let (master, after) = (json(self)?, json(&read)?);
        let mut next = own.to_vec();
        for at in command.overwrite_paths() {
            let Some(value) = value_at(&after, &at).flatten() else {
                continue;
            };
            let seen = value_at(&master, &at).flatten();
            next.retain(|known| known.at != at);
            if seen.as_ref() != Some(&value) {
                next.push(Overwrite { at, value, seen });
            }
        }
        Ok((next != own).then_some(next))
    }

    /// One canvas command at this use's home (`slot` is the use's owner, `story:<chapter>/<level>`):
    /// the weave change applied and `version` bumped. An instance changes nothing here: its overwrites go
    /// through `overwrite`, the rest is refused with "Clone it first"; `false` = the command changed nothing,
    /// as `results::edit::Command` says.
    pub fn edit(&mut self, slot: &str, check: &sp::Weave, command: &Command) -> Result<bool, String> {
        if self.use_at(slot).locked() {
            return Err(CLONE_FIRST.into());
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
                let item = self
                    .spores
                    .iter_mut()
                    .find(|known| known.id == *spore && known.kind == builtin::PROMPT)
                    .and_then(|known| known.interface.as_mut())
                    .and_then(|interface| interface.items.iter_mut().find(|item| item.id == builtin::PROMPT_ITEM))
                    .ok_or("This spore holds no prompt.")?;
                if item.text.as_deref() == Some(text.as_str()) {
                    return Ok(false);
                }
                // what the engine cannot read is refused here, not at the run: a broken brace, a function, a list
                if let Some(problem) = deck_space::variables::syntax_problems(text).into_iter().next() {
                    return Err(problem.text);
                }
                item.text = Some(text.clone());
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
